/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `declarativeNetRequest` rules and their matcher.
//!
//! <https://developer.chrome.com/docs/extensions/reference/api/declarativeNetRequest>
//!
//! Each rule's `urlFilter` is compiled to a regular expression, and every
//! rule is tried on every request. That is enough for a spike. Filter lists
//! with tens of thousands of rules need an index, as the `adblock` crate
//! builds, before this goes further.
//!
//! Crow sets no limit on the number of rules or regex rules.

use std::fmt;

use regex::{Regex, RegexBuilder};
use serde::Deserialize;
use url::Url;

use crate::request::{RequestDetails, ResourceType, host_is_within};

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
    /// `regexSubstitution`: the `regexFilter` match, with `\1`..`\9`
    /// replaced by its groups.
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
    url_pattern: Option<Regex>,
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
    Redirect(Url),
}

impl Rule {
    /// Whether the rule's condition holds for `request`.
    pub fn matches(&self, request: &RequestDetails) -> bool {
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

        self.url_pattern
            .as_ref()
            .is_none_or(|pattern| pattern.is_match(request.url.as_str()))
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
                Some(RuleOutcome::Redirect(upgraded))
            },
            RuleAction::Redirect(Redirect::Url(url)) => Some(RuleOutcome::Redirect(url.clone())),
            RuleAction::Redirect(Redirect::RegexSubstitution(substitution)) => {
                let pattern = self.url_pattern.as_ref()?;
                let captures = pattern.captures(request.url.as_str())?;
                let mut target = String::new();
                captures.expand(substitution, &mut target);
                Url::parse(&target).ok().map(RuleOutcome::Redirect)
            },
        }
    }
}

/// The rules of one ruleset, in the order they were given.
#[derive(Clone, Debug, Default)]
pub struct Ruleset {
    pub rules: Vec<Rule>,
    /// Rules that were left out, with the reason. Chrome also skips rules it
    /// cannot load in a static ruleset rather than rejecting the extension.
    pub skipped: Vec<SkippedRule>,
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
    pub fn parse(json: &str) -> Result<Ruleset, RulesetError> {
        let values: Vec<serde_json::Value> = serde_json::from_str(json).map_err(RulesetError)?;
        let mut ruleset = Ruleset::default();
        for value in values {
            let id = value
                .get("id")
                .and_then(serde_json::Value::as_u64)
                .and_then(|id| u32::try_from(id).ok());
            let compiled = serde_json::from_value::<RawRule>(value)
                .map_err(|error| error.to_string())
                .and_then(RawRule::compile);
            match compiled {
                Ok(rule) => ruleset.rules.push(rule),
                Err(reason) => ruleset.skipped.push(SkippedRule { id, reason }),
            }
        }
        Ok(ruleset)
    }

    /// The highest-priority rule matching `request` and its outcome, using
    /// Chrome's order for ties.
    pub fn evaluate(&self, request: &RequestDetails) -> Option<(&Rule, RuleOutcome)> {
        self.rules
            .iter()
            .filter(|rule| rule.matches(request))
            .filter_map(|rule| rule.outcome(request).map(|outcome| (rule, outcome)))
            .min_by_key(|(rule, _)| {
                (
                    std::cmp::Reverse(rule.priority),
                    rule.action.tie_break_rank(),
                )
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

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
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
                    (Some(url), None) => RuleAction::Redirect(Redirect::Url(
                        Url::parse(&url).map_err(|error| error.to_string())?,
                    )),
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
            (Some(filter), None) => Some(url_filter_to_regex(
                filter,
                condition.is_url_filter_case_sensitive,
            )?),
            (None, Some(regex)) => Some(
                RegexBuilder::new(regex)
                    .case_insensitive(!condition.is_url_filter_case_sensitive)
                    .build()
                    .map_err(|error| error.to_string())?,
            ),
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

/// Compiles a `urlFilter` to a regular expression.
///
/// - `||` at the start anchors to the start of a host label.
/// - `|` at the start or end anchors to the start or end of the URL.
/// - `*` matches anything; `^` matches a separator or the end of the URL.
pub fn url_filter_to_regex(filter: &str, case_sensitive: bool) -> Result<Regex, String> {
    if !filter.is_ascii() {
        return Err("urlFilter must be ASCII".into());
    }
    let mut pattern = String::new();
    let mut rest = filter;
    if let Some(after) = rest.strip_prefix("||") {
        // Scheme, optional user info, then any whole subdomain labels.
        pattern.push_str(r"^[a-z][a-z0-9+.\-]*://(?:[^/?#]*@)?(?:[^/?#]*\.)?");
        rest = after;
    } else if let Some(after) = rest.strip_prefix('|') {
        pattern.push('^');
        rest = after;
    }
    let (rest, anchored_end) = match rest.strip_suffix('|') {
        Some(before) => (before, true),
        None => (rest, false),
    };
    for character in rest.chars() {
        match character {
            '*' => pattern.push_str(".*"),
            '^' => pattern.push_str(r"(?:[^A-Za-z0-9_\-.%]|$)"),
            other => pattern.push_str(&regex::escape(&other.to_string())),
        }
    }
    if anchored_end {
        pattern.push('$');
    }
    RegexBuilder::new(&pattern)
        .case_insensitive(!case_sensitive)
        .build()
        .map_err(|error| error.to_string())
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
    fn domain_anchor_and_separator() {
        let regex = url_filter_to_regex("||ads.example^", false).unwrap();
        assert!(regex.is_match("https://ads.example/banner.js"));
        assert!(regex.is_match("https://cdn.ads.example:8080/x"));
        assert!(regex.is_match("http://ads.example"));
        assert!(!regex.is_match("https://badads.example/"));
        assert!(!regex.is_match("https://ads.example.com/"));
        assert!(!regex.is_match("https://site.example/?u=https://ads.example/"));
    }

    #[test]
    fn plain_anchors_and_wildcards() {
        let regex = url_filter_to_regex("|https://*/track.gif|", false).unwrap();
        assert!(regex.is_match("https://a.example/track.gif"));
        assert!(!regex.is_match("https://a.example/track.gif?x"));
        let unanchored = url_filter_to_regex("/pixel.", false).unwrap();
        assert!(unanchored.is_match("https://a.example/img/PIXEL.png"));
        let case_sensitive = url_filter_to_regex("/pixel.", true).unwrap();
        assert!(!case_sensitive.is_match("https://a.example/img/PIXEL.png"));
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
            RuleOutcome::Redirect(Url::parse("https://site.example/a").unwrap())
        );
        let ad = request("https://ads.example/a", ResourceType::Image);
        assert_eq!(
            rules.evaluate(&ad).unwrap().1,
            RuleOutcome::Redirect(Url::parse("https://noop.example/").unwrap())
        );
        let dirty = request("https://cdn.example/dirty", ResourceType::Image);
        assert_eq!(
            rules.evaluate(&dirty).unwrap().1,
            RuleOutcome::Redirect(Url::parse("https://cdn.example/clean").unwrap())
        );
        // An https URL has nothing to upgrade, so rule 1 does not apply.
        let secure = request("https://site.example/a", ResourceType::Image);
        assert!(rules.evaluate(&secure).is_none());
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

    #[test]
    fn substitution_syntax() {
        assert_eq!(substitution_to_regex_syntax(r"a\1b$c\\"), "a${1}b$$c\\");
    }
}
