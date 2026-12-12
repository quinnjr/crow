/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `declarativeNetRequest` rules and their matcher.
//!
//! <https://developer.chrome.com/docs/extensions/reference/api/declarativeNetRequest>
//!
//! A [`Ruleset`] keeps its rules in the order they take precedence, and an
//! index from URL tokens to rules. Each rule is filed under one token that
//! any URL it matches must contain whole, the rarest such token among the
//! ruleset's rules. A request tries only the rules filed under its URL's
//! tokens, plus the few rules that have no token, and stops at the first
//! that applies. `urlFilter` patterns are matched by hand, without regular
//! expressions; only `regexFilter` rules use the `regex` crate.
//!
//! Satellite sets no limit on the number of rules. It keeps Chrome's limit of
//! 1,000 `regexFilter` rules per extension, and limits the memory each
//! regular expression may take.

use std::cmp::Reverse;
use std::fmt;

use regex::{Regex, RegexBuilder};
use rustc_hash::FxHashMap;
use serde::de::{SeqAccess, Visitor};
use serde::{Deserialize, Deserializer as _};
use url::Url;

use crate::request::{RequestDetails, ResourceType, host_is_within, is_allowed_redirect_target};
use crate::url_filter::{PreparedUrl, UrlFilter};

/// A request with its URL prepared for matching. Make one per request and
/// pass it to every ruleset.
pub struct PreparedRequest<'a> {
    pub details: &'a RequestDetails,
    pub url: PreparedUrl<'a>,
}

impl<'a> PreparedRequest<'a> {
    pub fn new(details: &'a RequestDetails) -> PreparedRequest<'a> {
        PreparedRequest {
            details,
            url: PreparedUrl::new(&details.url),
        }
    }
}

/// A rule's URL condition.
#[derive(Clone, Debug)]
enum UrlPattern {
    Filter(UrlFilter),
    Regex(Regex),
}

/// What a matching rule does.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RuleAction {
    Block,
    Allow,
    /// Allows the frame request and, in Chrome, everything in that frame.
    /// The spike treats it as `Allow` for the frame request only.
    AllowAllRequests,
    /// Rewrites `http` to `https` and `ws` to `wss`.
    UpgradeScheme,
    Redirect(Redirect),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Redirect {
    Url(Url),
    /// `regexSubstitution`: the first match of `regexFilter` in the URL is
    /// replaced by this, with `\1`..`\9` standing for its groups. The rest
    /// of the URL is kept.
    RegexSubstitution(String),
}

impl RuleAction {
    /// The order Chrome breaks ties in between rules of the same priority.
    /// Lower wins.
    fn tie_break_rank(&self) -> u8 {
        match self {
            RuleAction::Allow | RuleAction::AllowAllRequests => 0,
            RuleAction::Block => 1,
            RuleAction::UpgradeScheme => 2,
            RuleAction::Redirect(_) => 3,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DomainType {
    FirstParty,
    ThirdParty,
}

/// One compiled rule.
#[derive(Clone, Debug)]
pub struct Rule {
    pub id: u32,
    pub priority: u32,
    pub action: RuleAction,
    url_pattern: Option<UrlPattern>,
    initiator_domains: Option<Vec<String>>,
    excluded_initiator_domains: Vec<String>,
    request_domains: Option<Vec<String>>,
    excluded_request_domains: Vec<String>,
    resource_types: Option<Vec<ResourceType>>,
    excluded_resource_types: Vec<ResourceType>,
    request_methods: Option<Vec<String>>,
    excluded_request_methods: Vec<String>,
    domain_type: Option<DomainType>,
}

/// The outcome of matching a rule: what to do, and for a redirect, where.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RuleOutcome {
    Allow,
    Block,
    /// `upgradeScheme`: the request's URL with `https` or `wss`.
    Upgrade(Url),
    Redirect(Url),
}

impl RuleOutcome {
    /// Chrome's order between outcomes of the same priority. Lower wins.
    pub(crate) fn rank(&self) -> u8 {
        match self {
            RuleOutcome::Allow => 0,
            RuleOutcome::Block => 1,
            RuleOutcome::Upgrade(_) => 2,
            RuleOutcome::Redirect(_) => 3,
        }
    }
}

impl Rule {
    /// Whether the rule's condition holds for `request`.
    pub fn matches(&self, prepared: &PreparedRequest) -> bool {
        let request = prepared.details;
        let host = request.host();
        let initiator_host = request.initiator_host();

        if let Some(types) = &self.resource_types {
            if !types.contains(&request.resource_type) {
                return false;
            }
        } else if self.excluded_resource_types.is_empty() &&
            request.resource_type == ResourceType::MainFrame
        {
            // Neither list given: every type except `main_frame`.
            return false;
        }
        if self
            .excluded_resource_types
            .contains(&request.resource_type)
        {
            return false;
        }

        let method = request.method.to_ascii_lowercase();
        if let Some(methods) = &self.request_methods &&
            !methods.contains(&method)
        {
            return false;
        }
        if self.excluded_request_methods.contains(&method) {
            return false;
        }

        if let Some(domains) = &self.request_domains &&
            !domains.iter().any(|domain| host_is_within(host, domain))
        {
            return false;
        }
        if self
            .excluded_request_domains
            .iter()
            .any(|domain| host_is_within(host, domain))
        {
            return false;
        }

        if let Some(domains) = &self.initiator_domains {
            let Some(initiator_host) = initiator_host else {
                return false;
            };
            if !domains
                .iter()
                .any(|domain| host_is_within(initiator_host, domain))
            {
                return false;
            }
        }
        if let Some(initiator_host) = initiator_host &&
            self.excluded_initiator_domains
                .iter()
                .any(|domain| host_is_within(initiator_host, domain))
        {
            return false;
        }

        match (&self.domain_type, request.is_third_party) {
            (Some(DomainType::ThirdParty), Some(false) | None) => return false,
            (Some(DomainType::FirstParty), Some(true)) => return false,
            _ => {},
        }

        match &self.url_pattern {
            None => true,
            Some(UrlPattern::Filter(filter)) => filter.matches(&prepared.url),
            Some(UrlPattern::Regex(regex)) => regex.is_match(request.url.as_str()),
        }
    }

    /// Ways to find this rule by token: the rule can match only a URL that
    /// contains every token of at least one alternative. `None` when it can
    /// match a URL without any particular token.
    fn index_alternatives(&self) -> Option<Vec<Vec<String>>> {
        if let Some(UrlPattern::Filter(filter)) = &self.url_pattern {
            let tokens = filter.tokens();
            if !tokens.is_empty() {
                return Some(vec![tokens]);
            }
        }
        // Each request domain's labels appear whole in the URL's host.
        let domains = self.request_domains.as_ref()?;
        let alternatives: Vec<Vec<String>> = domains
            .iter()
            .map(|domain| {
                domain
                    .split(|c: char| !c.is_ascii_alphanumeric())
                    .filter(|label| !label.is_empty())
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            })
            .collect();
        if alternatives.is_empty() || alternatives.iter().any(Vec::is_empty) {
            return None;
        }
        Some(alternatives)
    }

    /// What the rule does to `request`, which it matches. `None` when the
    /// action does not apply, such as an upgrade of an `https` URL.
    pub fn outcome(&self, request: &RequestDetails) -> Option<RuleOutcome> {
        match &self.action {
            RuleAction::Allow | RuleAction::AllowAllRequests => Some(RuleOutcome::Allow),
            RuleAction::Block => Some(RuleOutcome::Block),
            RuleAction::UpgradeScheme => {
                let scheme = match request.url.scheme() {
                    "http" => "https",
                    "ws" => "wss",
                    _ => return None,
                };
                let mut upgraded = request.url.clone();
                upgraded.set_scheme(scheme).ok()?;
                Some(RuleOutcome::Upgrade(upgraded))
            },
            RuleAction::Redirect(Redirect::Url(url)) => Some(RuleOutcome::Redirect(url.clone())),
            RuleAction::Redirect(Redirect::RegexSubstitution(substitution)) => {
                let Some(UrlPattern::Regex(pattern)) = &self.url_pattern else {
                    return None;
                };
                let url = request.url.as_str();
                if !pattern.is_match(url) {
                    return None;
                }
                let target = pattern.replace(url, substitution.as_str());
                Url::parse(&target).ok().map(RuleOutcome::Redirect)
            },
        }
    }
}

/// Reads a ruleset's array of rules, compiling each as it is read, except
/// `regexFilter` rules, which wait for [`ParsedRuleset::compile`].
struct RulesVisitor;

impl<'de> Visitor<'de> for RulesVisitor {
    type Value = ParsedRuleset;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a JSON array of rules")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let mut parsed = ParsedRuleset::default();
        while let Some(value) = seq.next_element::<serde_json::Value>()? {
            let id = value
                .get("id")
                .and_then(serde_json::Value::as_u64)
                .and_then(|id| u32::try_from(id).ok());
            let compiled = match serde_json::from_value::<RawRule>(value) {
                Ok(raw) if raw.condition.regex_filter.is_some() => {
                    parsed.regex_rules.push((id, raw));
                    continue;
                },
                Ok(raw) => raw.compile(),
                Err(error) => Err(error.to_string()),
            };
            match compiled {
                Ok(rule) => parsed.rules.push(rule),
                Err(reason) => parsed.skip(id, reason),
            }
        }
        Ok(parsed)
    }
}

/// A ruleset that has been read but whose `regexFilter` rules are not
/// compiled yet. See [`Ruleset::read`].
#[derive(Default)]
pub struct ParsedRuleset {
    rules: Vec<Rule>,
    regex_rules: Vec<(Option<u32>, RawRule)>,
    skipped: Vec<SkippedRule>,
    skipped_count: usize,
}

impl ParsedRuleset {
    /// How many `regexFilter` rules the ruleset has.
    pub fn regex_rule_count(&self) -> usize {
        self.regex_rules.len()
    }

    /// Compiles the first `regex_quota` `regexFilter` rules, in file order,
    /// skipping the rest, and indexes the ruleset.
    pub fn compile(mut self, regex_quota: usize) -> Ruleset {
        for (position, (id, raw)) in std::mem::take(&mut self.regex_rules)
            .into_iter()
            .enumerate()
        {
            if position >= regex_quota {
                self.skip(id, format!("more than {MAX_REGEX_RULES} regexFilter rules"));
                continue;
            }
            match raw.compile() {
                Ok(rule) => self.rules.push(rule),
                Err(reason) => self.skip(id, reason),
            }
        }
        let mut ruleset = Ruleset::new(self.rules, self.skipped);
        ruleset.skipped_count = self.skipped_count;
        ruleset
    }

    fn skip(&mut self, id: Option<u32>, reason: String) {
        self.skipped_count += 1;
        if self.skipped.len() < MAX_SKIPPED_REASONS {
            self.skipped.push(SkippedRule { id, reason });
        }
    }
}

/// The most `regexFilter` rules an extension may have, as in Chrome.
pub const MAX_REGEX_RULES: usize = 1000;
/// The most memory one compiled `regexFilter` may take, and the most its
/// matching cache may grow to.
const REGEX_SIZE_LIMIT: usize = 128 << 10;
/// How many skipped rules a ruleset keeps the reason for. The rest are only
/// counted, so a ruleset of junk cannot fill memory with reasons.
const MAX_SKIPPED_REASONS: usize = 1000;

/// The rules of one ruleset, highest precedence first, and their index.
#[derive(Clone, Debug, Default)]
pub struct Ruleset {
    pub rules: Vec<Rule>,
    /// Rules that were left out, with the reason. Chrome also skips rules it
    /// cannot load in a static ruleset rather than rejecting the extension.
    /// Only the first 1,000 are kept; [`Ruleset::skipped_count`] counts all.
    pub skipped: Vec<SkippedRule>,
    skipped_count: usize,
    index: RuleIndex,
}

#[derive(Clone, Debug, Default)]
struct RuleIndex {
    /// Positions in `rules`, ascending, by the token they are filed under.
    buckets: FxHashMap<Box<str>, Vec<u32>>,
    /// Positions of rules with no token, ascending.
    unindexed: Vec<u32>,
}

/// Tokens nearly every URL has. A rule is filed under one of these only if
/// it has nothing better.
fn is_common_token(token: &str) -> bool {
    matches!(
        token,
        "http" | "https" | "www" | "com" | "net" | "org" | "js" | "html" | "php" | "ws" | "wss"
    )
}

impl RuleIndex {
    fn build(rules: &[Rule]) -> RuleIndex {
        let alternatives: Vec<_> = rules.iter().map(Rule::index_alternatives).collect();
        let mut counts: FxHashMap<&str, u32> = FxHashMap::default();
        for alternative in alternatives.iter().flatten().flatten() {
            for token in alternative {
                *counts.entry(token.as_str()).or_default() += 1;
            }
        }
        let mut index = RuleIndex::default();
        for (position, rule_alternatives) in alternatives.iter().enumerate() {
            let position = position as u32;
            let Some(rule_alternatives) = rule_alternatives else {
                index.unindexed.push(position);
                continue;
            };
            for alternative in rule_alternatives {
                let Some(best) = alternative.iter().min_by_key(|token| {
                    (
                        is_common_token(token),
                        counts.get(token.as_str()).copied().unwrap_or(0),
                        Reverse(token.len()),
                    )
                }) else {
                    continue;
                };
                let bucket = index.buckets.entry(best.as_str().into()).or_default();
                // A rule with two alternatives under one token is filed once.
                if bucket.last() != Some(&position) {
                    bucket.push(position);
                }
            }
        }
        index
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SkippedRule {
    pub id: Option<u32>,
    pub reason: String,
}

#[derive(Debug)]
pub struct RulesetError(serde_json::Error);

impl fmt::Display for RulesetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ruleset is not a JSON array of rules: {}", self.0)
    }
}

impl std::error::Error for RulesetError {}

impl Ruleset {
    /// Parses a ruleset file: a JSON array of rules.
    ///
    /// Satellite sets no limit on the number of rules, but keeps Chrome's limit
    /// of 1,000 `regexFilter` rules: they are slower to match, and many are
    /// tried on every request. Rules past it are skipped. To share the limit
    /// between an extension's rulesets, use [`Ruleset::read`] and
    /// [`ParsedRuleset::compile`].
    pub fn parse(json: &str) -> Result<Ruleset, RulesetError> {
        Ok(Ruleset::read(json)?.compile(MAX_REGEX_RULES))
    }

    /// Reads a ruleset file, compiling all but its `regexFilter` rules. The
    /// array is read one rule at a time, so a large file is never held as
    /// JSON values all at once.
    pub fn read(json: &str) -> Result<ParsedRuleset, RulesetError> {
        let mut deserializer = serde_json::Deserializer::from_str(json);
        let parsed = deserializer
            .deserialize_seq(RulesVisitor)
            .map_err(RulesetError)?;
        deserializer.end().map_err(RulesetError)?;
        Ok(parsed)
    }

    /// How many rules were skipped.
    pub fn skipped_count(&self) -> usize {
        self.skipped_count
    }

    /// A ruleset of `rules`, sorted by precedence and indexed.
    pub fn new(mut rules: Vec<Rule>, skipped: Vec<SkippedRule>) -> Ruleset {
        rules.sort_by_key(|rule| (Reverse(rule.priority), rule.action.tie_break_rank()));
        let index = RuleIndex::build(&rules);
        Ruleset {
            rules,
            skipped_count: skipped.len(),
            skipped,
            index,
        }
    }

    /// How many rules have no token, and so are tried on every request.
    pub fn unindexed_rule_count(&self) -> usize {
        self.index.unindexed.len()
    }

    /// The highest-priority rule matching `request` and its outcome, using
    /// Chrome's order for ties.
    pub fn evaluate(&self, request: &RequestDetails) -> Option<(&Rule, RuleOutcome)> {
        self.evaluate_prepared(&PreparedRequest::new(request))
    }

    /// [`Ruleset::evaluate`] for a request already prepared.
    pub fn evaluate_prepared(&self, request: &PreparedRequest) -> Option<(&Rule, RuleOutcome)> {
        let mut candidates = self.index.unindexed.clone();
        for token in request.url.tokens() {
            if let Some(bucket) = self.index.buckets.get(token) {
                candidates.extend_from_slice(bucket);
            }
        }
        candidates.sort_unstable();
        candidates.dedup();
        // Rules are in order of precedence, so the first that applies wins.
        candidates.into_iter().find_map(|position| {
            let rule = &self.rules[position as usize];
            if !rule.matches(request) {
                return None;
            }
            rule.outcome(request.details).map(|outcome| (rule, outcome))
        })
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawRule {
    id: u32,
    #[serde(default = "default_priority")]
    priority: u32,
    action: RawAction,
    #[serde(default)]
    condition: RawCondition,
}

fn default_priority() -> u32 {
    1
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawAction {
    #[serde(rename = "type")]
    kind: String,
    redirect: Option<RawRedirect>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawRedirect {
    url: Option<String>,
    regex_substitution: Option<String>,
    extension_path: Option<String>,
    transform: Option<serde_json::Value>,
}

/// Unknown condition keys, such as `responseHeaders`, make the rule fail to
/// load: ignoring one would make the rule match more than it should.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RawCondition {
    url_filter: Option<String>,
    regex_filter: Option<String>,
    #[serde(default)]
    is_url_filter_case_sensitive: bool,
    initiator_domains: Option<Vec<String>>,
    #[serde(default)]
    excluded_initiator_domains: Vec<String>,
    request_domains: Option<Vec<String>>,
    #[serde(default)]
    excluded_request_domains: Vec<String>,
    resource_types: Option<Vec<ResourceType>>,
    #[serde(default)]
    excluded_resource_types: Vec<ResourceType>,
    request_methods: Option<Vec<String>>,
    #[serde(default)]
    excluded_request_methods: Vec<String>,
    domain_type: Option<String>,
}

impl RawRule {
    fn compile(self) -> Result<Rule, String> {
        if self.id == 0 {
            return Err("rule ids start at 1".into());
        }
        let condition = self.condition;
        let action = match self.action.kind.as_str() {
            "block" => RuleAction::Block,
            "allow" => RuleAction::Allow,
            "allowAllRequests" => RuleAction::AllowAllRequests,
            "upgradeScheme" => RuleAction::UpgradeScheme,
            "redirect" => {
                let redirect = self
                    .action
                    .redirect
                    .ok_or("redirect rule has no redirect")?;
                if redirect.extension_path.is_some() || redirect.transform.is_some() {
                    return Err("redirect.extensionPath and redirect.transform are not \
                                supported yet"
                        .into());
                }
                match (redirect.url, redirect.regex_substitution) {
                    (Some(url), None) => {
                        let url = Url::parse(&url).map_err(|error| error.to_string())?;
                        if !is_allowed_redirect_target(&url) {
                            return Err(format!("{url} is not a redirect target Satellite allows"));
                        }
                        RuleAction::Redirect(Redirect::Url(url))
                    },
                    (None, Some(substitution)) if condition.regex_filter.is_some() => {
                        RuleAction::Redirect(Redirect::RegexSubstitution(
                            substitution_to_regex_syntax(&substitution),
                        ))
                    },
                    _ => {
                        return Err("redirect needs exactly one of url or regexSubstitution \
                                     (with regexFilter)"
                            .into());
                    },
                }
            },
            other => return Err(format!("action type {other:?} is not supported yet")),
        };

        let url_pattern = match (&condition.url_filter, &condition.regex_filter) {
            (Some(_), Some(_)) => return Err("urlFilter and regexFilter are exclusive".into()),
            (Some(filter), None) => Some(UrlPattern::Filter(UrlFilter::parse(
                filter,
                condition.is_url_filter_case_sensitive,
            )?)),
            (None, Some(regex)) => Some(UrlPattern::Regex(
                RegexBuilder::new(regex)
                    .case_insensitive(!condition.is_url_filter_case_sensitive)
                    .size_limit(REGEX_SIZE_LIMIT)
                    .dfa_size_limit(REGEX_SIZE_LIMIT)
                    .build()
                    .map_err(|error| error.to_string())?,
            )),
            (None, None) => None,
        };

        let domain_type = match condition.domain_type.as_deref() {
            None => None,
            Some("firstParty") => Some(DomainType::FirstParty),
            Some("thirdParty") => Some(DomainType::ThirdParty),
            Some(other) => return Err(format!("unknown domainType {other:?}")),
        };

        let lower = |list: Vec<String>| -> Vec<String> {
            list.into_iter().map(|s| s.to_ascii_lowercase()).collect()
        };
        Ok(Rule {
            id: self.id,
            priority: self.priority.max(1),
            action,
            url_pattern,
            initiator_domains: condition.initiator_domains.map(lower),
            excluded_initiator_domains: lower(condition.excluded_initiator_domains),
            request_domains: condition.request_domains.map(lower),
            excluded_request_domains: lower(condition.excluded_request_domains),
            resource_types: condition.resource_types,
            excluded_resource_types: condition.excluded_resource_types,
            request_methods: condition.request_methods.map(lower),
            excluded_request_methods: lower(condition.excluded_request_methods),
            domain_type,
        })
    }
}

/// `regexSubstitution` writes groups as `\1`; the `regex` crate wants `${1}`.
fn substitution_to_regex_syntax(substitution: &str) -> String {
    let mut out = String::new();
    let mut characters = substitution.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '\\' if characters.peek().is_some_and(char::is_ascii_digit) => {
                let digit = characters.next().unwrap_or('0');
                out.push_str("${");
                out.push(digit);
                out.push('}');
            },
            '\\' if characters.peek() == Some(&'\\') => {
                characters.next();
                out.push('\\');
            },
            '$' => out.push_str("$$"),
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(url: &str, resource_type: ResourceType) -> RequestDetails {
        RequestDetails {
            url: Url::parse(url).unwrap(),
            method: "GET".into(),
            resource_type,
            initiator: Some(Url::parse("https://news.example/").unwrap()),
            is_third_party: Some(true),
        }
    }

    fn ruleset(json: &str) -> Ruleset {
        let ruleset = Ruleset::parse(json).unwrap();
        assert!(ruleset.skipped.is_empty(), "{:?}", ruleset.skipped);
        ruleset
    }

    #[test]
    fn block_by_domain_and_type() {
        let rules = ruleset(
            r#"[{"id":1,"action":{"type":"block"},
                 "condition":{"urlFilter":"||tracker.example^",
                              "resourceTypes":["script","image"]}}]"#,
        );
        let blocked = request("https://tracker.example/t.js", ResourceType::Script);
        assert_eq!(rules.evaluate(&blocked).unwrap().1, RuleOutcome::Block);
        let stylesheet = request("https://tracker.example/t.css", ResourceType::Stylesheet);
        assert!(rules.evaluate(&stylesheet).is_none());
    }

    #[test]
    fn default_types_exclude_main_frame() {
        let rules = ruleset(r#"[{"id":1,"action":{"type":"block"},"condition":{}}]"#);
        assert!(
            rules
                .evaluate(&request("https://a.example/", ResourceType::MainFrame))
                .is_none()
        );
        assert!(
            rules
                .evaluate(&request("https://a.example/", ResourceType::SubFrame))
                .is_some()
        );
    }

    #[test]
    fn allow_beats_block_at_equal_priority_but_not_below() {
        let rules = ruleset(
            r#"[{"id":1,"action":{"type":"block"},"condition":{"urlFilter":"ads"}},
                {"id":2,"action":{"type":"allow"},"condition":{"urlFilter":"ads/ok"}}]"#,
        );
        let request_ok = request("https://a.example/ads/ok.js", ResourceType::Script);
        assert_eq!(rules.evaluate(&request_ok).unwrap().1, RuleOutcome::Allow);

        let rules = ruleset(
            r#"[{"id":1,"priority":2,"action":{"type":"block"},"condition":{"urlFilter":"ads"}},
                {"id":2,"action":{"type":"allow"},"condition":{"urlFilter":"ads/ok"}}]"#,
        );
        assert_eq!(rules.evaluate(&request_ok).unwrap().1, RuleOutcome::Block);
    }

    #[test]
    fn domain_type_and_initiator_conditions() {
        let rules = ruleset(
            r#"[{"id":1,"action":{"type":"block"},
                 "condition":{"domainType":"thirdParty",
                              "excludedInitiatorDomains":["trusted.example"]}}]"#,
        );
        let mut third_party = request("https://cdn.example/x.js", ResourceType::Script);
        assert!(rules.evaluate(&third_party).is_some());
        third_party.initiator = Some(Url::parse("https://www.trusted.example/").unwrap());
        assert!(rules.evaluate(&third_party).is_none());
        let mut first_party = request("https://cdn.example/x.js", ResourceType::Script);
        first_party.is_third_party = Some(false);
        assert!(rules.evaluate(&first_party).is_none());
    }

    #[test]
    fn methods_and_request_domains() {
        let rules = ruleset(
            r#"[{"id":1,"action":{"type":"block"},
                 "condition":{"requestMethods":["post"],
                              "requestDomains":["collect.example"]}}]"#,
        );
        let mut post = request("https://eu.collect.example/b", ResourceType::Xmlhttprequest);
        post.method = "POST".into();
        assert!(rules.evaluate(&post).is_some());
        let get = request("https://eu.collect.example/b", ResourceType::Xmlhttprequest);
        assert!(rules.evaluate(&get).is_none());
    }

    #[test]
    fn upgrade_scheme_and_redirects() {
        let rules = ruleset(
            r#"[{"id":1,"action":{"type":"upgradeScheme"},"condition":{"urlFilter":"|http://"}},
                {"id":2,"action":{"type":"redirect","redirect":{"url":"https://noop.example/"}},
                 "condition":{"urlFilter":"||ads.example^"}},
                {"id":3,"action":{"type":"redirect","redirect":{
                    "regexSubstitution":"https://\\1/clean"}},
                 "condition":{"regexFilter":"^https://(cdn\\.example)/dirty"}}]"#,
        );
        let insecure = request("http://site.example/a", ResourceType::Image);
        assert_eq!(
            rules.evaluate(&insecure).unwrap().1,
            RuleOutcome::Upgrade(Url::parse("https://site.example/a").unwrap())
        );
        let ad = request("https://ads.example/a", ResourceType::Image);
        assert_eq!(
            rules.evaluate(&ad).unwrap().1,
            RuleOutcome::Redirect(Url::parse("https://noop.example/").unwrap())
        );
        // The rest of the URL after the match is kept.
        let dirty = request("https://cdn.example/dirty/page?x=1", ResourceType::Image);
        assert_eq!(
            rules.evaluate(&dirty).unwrap().1,
            RuleOutcome::Redirect(Url::parse("https://cdn.example/clean/page?x=1").unwrap())
        );
        // An https URL has nothing to upgrade, so rule 1 does not apply.
        let secure = request("https://site.example/a", ResourceType::Image);
        assert!(rules.evaluate(&secure).is_none());
    }

    #[test]
    fn redirects_to_unsafe_schemes_are_skipped() {
        for target in [
            "javascript:alert(1)",
            "file:///etc/passwd",
            "data:text/html,x",
            "https://user:pass@a.example/",
        ] {
            let rules = Ruleset::parse(&format!(
                r#"[{{"id":1,"action":{{"type":"redirect","redirect":{{"url":"{target}"}}}},
                     "condition":{{"urlFilter":"x"}}}}]"#
            ))
            .unwrap();
            assert!(rules.rules.is_empty(), "{target}");
        }
    }

    #[test]
    fn regex_rules_past_the_limit_are_skipped() {
        let rules: Vec<String> = (1..=MAX_REGEX_RULES + 2)
            .map(|id| {
                format!(
                    r#"{{"id":{id},"action":{{"type":"block"}},"condition":{{"regexFilter":"a{id}b"}}}}"#
                )
            })
            .collect();
        let ruleset = Ruleset::parse(&format!("[{}]", rules.join(","))).unwrap();
        assert_eq!(ruleset.rules.len(), MAX_REGEX_RULES);
        assert_eq!(ruleset.skipped.len(), 2);

        // A ruleset compiled with a smaller share keeps its first rules.
        let two = r#"[{"id":1,"action":{"type":"block"},"condition":{"regexFilter":"a"}},
                      {"id":2,"action":{"type":"block"},"condition":{"regexFilter":"b"}}]"#;
        let parsed = Ruleset::read(two).unwrap();
        assert_eq!(parsed.regex_rule_count(), 2);
        let ruleset = parsed.compile(1);
        assert_eq!(ruleset.rules[0].id, 1);
        assert_eq!(ruleset.skipped[0].id, Some(2));
    }

    #[test]
    fn huge_regexes_are_skipped() {
        let huge = r#"[{"id":1,"action":{"type":"block"},"condition":{"regexFilter":"(?:\\w{100}){100}"}}]"#;
        let ruleset = Ruleset::parse(huge).unwrap();
        assert!(ruleset.rules.is_empty());
        assert_eq!(ruleset.skipped_count(), 1);
    }

    #[test]
    fn only_some_skip_reasons_are_kept() {
        let junk = format!("[{}]", vec!["{}"; MAX_SKIPPED_REASONS + 5].join(","));
        let ruleset = Ruleset::parse(&junk).unwrap();
        assert_eq!(ruleset.skipped.len(), MAX_SKIPPED_REASONS);
        assert_eq!(ruleset.skipped_count(), MAX_SKIPPED_REASONS + 5);
        assert!(Ruleset::parse("[] trailing").is_err());
        assert!(Ruleset::parse("{}").is_err());
    }

    #[test]
    fn unsupported_rules_are_skipped_not_fatal() {
        let rules = Ruleset::parse(
            r#"[{"id":1,"action":{"type":"modifyHeaders"},"condition":{}},
                {"id":2,"action":{"type":"block"},"condition":{"urlFilter":"x","regexFilter":"x"}},
                {"id":3,"action":{"type":"block"},"condition":{"urlFilter":"ok"}}]"#,
        )
        .unwrap();
        assert_eq!(rules.rules.len(), 1);
        assert_eq!(rules.skipped.len(), 2);
        assert_eq!(rules.skipped[0].id, Some(1));
        assert!(Ruleset::parse("{}").is_err());
    }

    /// The index must find exactly what trying every rule in order finds.
    #[test]
    fn index_agrees_with_trying_every_rule() {
        let filters = [
            "||ads.example^",
            "||example^",
            "/banner/",
            "banner",
            "|https://cdn.example/",
            "track*pixel",
            "*.gif|",
            "^ad^",
            "/ad^",
            "-ad-",
            "%20ad",
            "cdn.example/lib",
        ];
        let mut json = Vec::new();
        for (index, filter) in filters.iter().enumerate() {
            for (offset, action) in ["block", "allow"].iter().enumerate() {
                json.push(format!(
                    r#"{{"id":{},"priority":{},"action":{{"type":"{action}"}},
                        "condition":{{"urlFilter":"{filter}"}}}}"#,
                    index * 2 + offset + 1,
                    (index + offset) % 3 + 1,
                ));
            }
        }
        json.push(
            r#"{"id":100,"action":{"type":"block"},
                "condition":{"requestDomains":["tracker.example","x-y.test"]}}"#
                .into(),
        );
        json.push(
            r#"{"id":101,"priority":5,"action":{"type":"block"},
                "condition":{"regexFilter":"/[0-9]+/pixel"}}"#
                .into(),
        );
        let rules = ruleset(&format!("[{}]", json.join(",")));
        // `banner`, `track*pixel` and `%20ad` (block and allow) and the regex.
        assert_eq!(rules.unindexed_rule_count(), 7);

        let urls = [
            "https://ads.example/x",
            "https://sub.ads.example/banner/1.gif",
            "https://cdn.example/lib/track/a/pixel",
            "https://a.example/ad/x",
            "https://a.example/ad",
            "https://a.example/bad-ad-x",
            "https://a.example/q?x=%20ad",
            "https://www.tracker.example/",
            "https://x-y.test/",
            "https://y.test/",
            "https://a.example/12/pixel",
            "https://example/",
            "https://notbanner.example/",
        ];
        for url in urls {
            let request = request(url, ResourceType::Image);
            let prepared = PreparedRequest::new(&request);
            let indexed = rules.evaluate_prepared(&prepared).map(|(rule, _)| rule.id);
            let brute_force = rules
                .rules
                .iter()
                .find(|rule| rule.matches(&prepared) && rule.outcome(&request).is_some())
                .map(|rule| rule.id);
            assert_eq!(indexed, brute_force, "{url}");
        }
    }

    #[test]
    fn unknown_condition_keys_skip_the_rule() {
        let rules = Ruleset::parse(
            r#"[{"id":1,"action":{"type":"block"},
                 "condition":{"urlFilter":"x","responseHeaders":[{"header":"a"}]}}]"#,
        )
        .unwrap();
        assert!(rules.rules.is_empty());
        assert_eq!(rules.skipped.len(), 1);
    }

    #[test]
    fn substitution_syntax() {
        assert_eq!(substitution_to_regex_syntax(r"a\1b$c\\"), "a${1}b$$c\\");
    }
}
