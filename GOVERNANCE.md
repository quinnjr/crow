# Governance

Satellite is run by one person. [Joseph Quinn](https://github.com/quinnjr) is the
project's benevolent dictator. The maintainer decides what goes into Satellite, and
that decision is final.

This document says how decisions get made. It is short on purpose.

## Who decides

The maintainer decides everything about the project, including:

- which pull requests are merged, changed, or closed;
- the roadmap, priorities, and which features Satellite will or won't have;
- architecture, dependencies, and changes to the build and tooling;
- releases, versioning, and when upstream Servo changes are merged in;
- the contribution rules in [CONTRIBUTING.md](CONTRIBUTING.md) and
  [AGENTS.md](AGENTS.md), and this document;
- who gets commit access or other permissions, and when they lose them;
- enforcement of the [Code of Conduct](CODE_OF_CONDUCT.md).

"Benevolent" means decisions are made in good faith, for the good of the
project, and with the reasons given when someone asks. It does not mean
decisions are put to a vote.

## What Satellite does not have

Satellite keeps its process as small as the project needs. It has:

- **No committees.** There is no steering committee, technical committee,
  working group, or council, and none will be created to make decisions.
- **No public comment periods.** Changes are not held open for a fixed time to
  collect feedback before they can land. A change is ready when the maintainer
  says it is.
- **No mandatory RFC process.** Nobody has to write a formal proposal and get
  it approved before starting work. For a large change, open an issue or a
  draft pull request and say what you plan to do. That is enough. If you want
  to write an RFC anyway, see [RFCs](#rfcs).
- **No voting.** Discussion helps the maintainer decide. It doesn't replace the
  decision, and the number of people for or against something doesn't settle it.
- **No consensus requirement.** Work doesn't wait for everyone to agree.

These processes are useful for large projects with many stakeholders. In a
project this size they mostly slow things down, so Satellite doesn't use them.

## How to influence a decision

Input is welcome, and it does change decisions. The way to give it:

- **Open an issue** on [quinnjr/satellite](https://github.com/quinnjr/satellite/issues)
  to report a problem or propose something.
- **Open a pull request.** Working code is the most persuasive argument.
- **Comment on an issue or pull request** with technical reasons, data, or test
  results. Concrete evidence carries more weight than opinion.

If you disagree with a decision, say so once, clearly, with your reasons. The
maintainer may change course. If not, the decision stands. Repeating
the same argument, or rallying others to repeat it, won't change it.

## RFCs

You can file a request for comments (RFC) as a
[GitHub issue](https://github.com/quinnjr/satellite/issues/new) when you want
feedback on a design before you build it. RFCs are optional, and they are
just issues:

- Put `RFC:` at the start of the title, for example
  `RFC: Run module scripts in Spacey`.
- Say what problem you are solving, what you propose, and what alternatives
  you considered. Keep it as short as the idea allows.
- Discussion happens in the issue's comments. There is no fixed comment
  period, no vote, and no separate repository or template.
- The maintainer accepts, rejects, or asks for changes, and closes the issue
  with the decision. An RFC can be decided as soon as the answer is clear.

An accepted RFC is a go-ahead, not a merge guarantee. The pull request that
implements it is reviewed like any other.

## Delegation

The maintainer may give other people commit access, review rights, or
responsibility for part of the code. They act on the maintainer's behalf, and
the maintainer can review, overrule, or revoke what they do at any time.
Delegation doesn't create a committee or a vote.

## Forking

Satellite is licensed under the [Mozilla Public License 2.0](LICENSE). If you
disagree with the project's direction, you are free to fork it, as Satellite forked
Servo. Please give your fork a different name.

## Relationship to Servo

Satellite is a separate project from [Servo](https://github.com/servo/servo). This
document governs Satellite only. Servo's governance, including its Technical
Steering Committee, applies to Servo and has no role in Satellite. Satellite has no say
in Servo's decisions either.

## Changes to this document

The maintainer can change this document at any time. Changes are made through
a normal pull request and recorded in [CHANGELOG.md](CHANGELOG.md).
