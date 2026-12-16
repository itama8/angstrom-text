//! The live template editor's assist, as pure functions of the text.
//!
//! - [`read`] finds rules in unfinished text and mends what can only mean one
//!   thing (units, `#` before hex colours, marker quotes, `next` spelling).
//! - [`press`] decides what a key does: Enter re-prints the rule one setting
//!   per line and opens a line for the next setting (on an empty line it
//!   leaves the rule; on a loose name it opens the rule), brackets and quotes
//!   close themselves, a typed closer steps over the one waiting, `}` tidies
//!   the rule, and Backspace removes an empty pair or an empty line.
//! - [`complete`] says what Tab would add: settings the rule does not have
//!   yet (prefix, initials `fs`, part `bottom`, or letters `pdl`), values the
//!   other rules use most, then starter values and the setting's words, units
//!   for bare numbers, a value attached to a name (`fs13`, `c#333`), a word
//!   that brings its setting (`center`), and new rules copied from the rule
//!   their name points to (`FigureCaption` from `Caption`). It only offers
//!   when the rest of the line is empty, so it never splits existing text.
//! - [`check`] lists problems on the text they concern; [`tidy`] prints the
//!   whole template in its canonical form for Apply.
//!
//! Offsets are byte offsets; the WASM bridge converts them to UTF-16.

mod check;
mod keys;
mod offer;
mod read;
mod rules;

pub use check::{check, Look, Problem};
pub use keys::{next_value, press, Edit};
pub use offer::{complete, Offer};
pub use read::{tidy, Token};
pub use rules::{move_rule, rule_blocks, RuleBlock};

#[cfg(test)]
mod tests;
