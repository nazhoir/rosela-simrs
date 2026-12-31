// SPDX-License-Identifier: AGPL-3.0-or-later
//! Clinical forms (screenings, assessments, risk scores) described as data.
//!
//! A form is a JSON file under `forms/`: its questions, how the answers are
//! scored and what the scores mean, with the source of the scoring. One
//! engine validates, scores, stores, shows and prints every form, so a new
//! form is a new file and not a new table and page.
//!
//! The text of a form is Indonesian because the people who fill it read it;
//! codes are English. A form whose wording belongs to someone else holds no
//! wording: it is marked `licensed` and only takes the scores of the copy
//! the facility has the right to use.
//!
//! A saved record keeps the definition it was filled with, so changing a
//! file never changes an old record.

mod catalogue;
mod evaluate;
mod letter;
mod measure;
mod model;

pub use catalogue::{all, digest, find, paths};
pub use evaluate::{
    Answers, Checked, Evaluation, Invalid, Outcome, ScoreResult, Subject, evaluate,
};
pub use letter::{FACTS, Facts, day, render};
pub use measure::{Rate, Tally, label_of, tally};
pub use model::{
    Applies, Author, Band, Category, Condition, Definition, Formula, Item, ItemKind, Letter, Level,
    Measure, Opt, PHRASE_LISTS, Paragraph, Points, Rule, Scope, Score, Section, Signer, Source,
};
