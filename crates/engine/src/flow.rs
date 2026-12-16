//! Deterministic pagination arithmetic.
//!
//! Pages are derived by arithmetic on sizes that a host has already measured
//! (line heights, row heights, padding). The engine never touches a DOM; a
//! browser or headless renderer supplies [`MeasuredBlock`] values through
//! [`FlowSource`].

use serde::{Deserialize, Serialize};

use crate::pages::PageSetup;

/// A block's measurements supplied by the host.
///
/// `ends[k]` is the height of the first `k` lines or rows (without padding),
/// so `ends.last()` is the full content height. `starts[k]` is the block
/// offset where line or row `k` begins. `space` is the part of `before` that
/// is dropped at the top of a page. `least` and `rest` are the fewest units
/// to leave on either side of a page break. `breaks`, when present, marks
/// which units may start a page. `head` is drawn again at the top of every
/// continuation: a table's repeated header rows and its "(continued)" label.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MeasuredBlock {
    pub before: f64,
    pub space: f64,
    pub after: f64,
    pub tail: f64,
    pub ends: Vec<f64>,
    pub starts: Vec<usize>,
    pub least: usize,
    pub rest: usize,
    pub breaks: Option<Vec<bool>>,
    #[serde(default)]
    pub head: f64,
}

impl MeasuredBlock {
    /// Offset where line or row `k` begins.
    pub fn start(&self, k: usize) -> usize {
        self.starts.get(k).copied().unwrap_or(0)
    }

    /// The rest of the block from offset `offset` (a value of `starts`), as
    /// a page that starts there sees it: no space above, `head` redrawn on
    /// top, and lines or rows counted from the break.
    pub fn from_offset(&self, offset: usize) -> MeasuredBlock {
        let total = self.ends.len().saturating_sub(1);
        if offset == 0 || total == 0 {
            return self.clone();
        }
        // The unit that starts at `offset` (the last one that starts before
        // it, should the host's offsets have moved).
        let from = (1..=total)
            .take_while(|&k| self.start(k) <= offset)
            .last()
            .unwrap_or(0);
        if from == 0 {
            return self.clone();
        }
        let base = self.ends[from];
        let ends: Vec<f64> = self.ends[from..].iter().map(|end| end - base).collect();
        let starts: Vec<usize> = if self.starts.len() > from {
            self.starts[from..].to_vec()
        } else {
            (0..ends.len()).map(|index| from + index).collect()
        };
        let breaks = self
            .breaks
            .as_ref()
            .map(|breaks| breaks.iter().skip(from).copied().collect());
        MeasuredBlock {
            before: self.head,
            space: 0.0,
            after: self.after,
            tail: self.tail,
            ends,
            starts,
            least: self.least,
            rest: self.rest,
            breaks,
            head: self.head,
        }
    }
}

/// Fewest lines (or rows) left on either side of a page break: Word's
/// `widowControl`, which is always on.
pub const WIDOW_LINES: usize = 2;

/// How a block holds on to its neighbours across a page break.
///
/// These mirror Word's paragraph properties so a DOCX export can map them
/// one-to-one: `next` is `keepNext`, `together` is `keepLines`, and
/// `previous` is `keepNext` on the block before this one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Keep {
    /// Stay on the same page as the start of the next block.
    #[serde(default)]
    pub next: bool,
    /// Stay on the same page as the end of the previous block.
    #[serde(default)]
    pub previous: bool,
    /// Never split this block across pages.
    #[serde(default)]
    pub together: bool,
}

impl Keep {
    /// No keep at all.
    pub const NONE: Self = Self {
        next: false,
        previous: false,
        together: false,
    };

    /// Parse a `keep` value: `none`, or any of `next`, `previous`,
    /// `together` separated by spaces.
    pub fn parse(value: &str) -> Result<Self, String> {
        let words: Vec<String> = value
            .split_whitespace()
            .map(str::to_ascii_lowercase)
            .collect();
        if words.is_empty() {
            return Err("keep needs a value".to_string());
        }
        if words == ["none"] {
            return Ok(Self::NONE);
        }
        let mut keep = Self::NONE;
        for word in &words {
            let slot = match word.as_str() {
                "next" => &mut keep.next,
                "previous" => &mut keep.previous,
                "together" => &mut keep.together,
                "none" => return Err("keep: none cannot be combined".to_string()),
                _ => return Err("keep must be next, previous, together or none".to_string()),
            };
            if *slot {
                return Err(format!("keep names {word} twice"));
            }
            *slot = true;
        }
        Ok(keep)
    }

    /// The canonical template text for this keep.
    pub fn text(self) -> String {
        let words: Vec<&str> = [
            (self.next, "next"),
            (self.previous, "previous"),
            (self.together, "together"),
        ]
        .iter()
        .filter(|(on, _)| *on)
        .map(|(_, word)| *word)
        .collect();
        if words.is_empty() {
            "none".to_string()
        } else {
            words.join(" ")
        }
    }
}

/// Host-provided measurements for pagination.
pub trait FlowSource {
    /// Number of top-level blocks.
    fn count(&self) -> usize;
    /// Sheet settings from the template.
    fn setup(&self) -> &PageSetup;
    /// Named page block `block` asks for, if any.
    fn page(&self, block: usize) -> Option<&str>;
    /// How block `block` holds on to its neighbours.
    fn keep(&self, _block: usize) -> Keep {
        Keep::NONE
    }
    /// Measure block `block` at `width`, starting at offset `from`.
    fn measure(&self, block: usize, width: f64, from: usize) -> MeasuredBlock;
}

/// Where a page starts in the document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Position {
    pub block: usize,
    pub offset: usize,
}

/// One laid-out page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Page {
    /// Block where the page starts.
    pub block: usize,
    /// Offset inside that block where the page starts.
    pub offset: usize,
    /// Height filled on this page, including hanging space below.
    pub used: f64,
    /// Named page requested by the starting block, if any.
    pub name: Option<String>,
}

/// A pagination result.
///
/// `pages` mirrors the incremental algorithm: slots may be `None` after
/// [`shift`] invalidates pages inside an edit, and are recomputed by
/// [`reflow`] / [`resume`]. Fully settled results contain only `Some` pages.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct FlowState {
    pub pages: Vec<Option<Page>>,
    /// Index of the first unsettled page when a reflow hit its page budget.
    pub pending: Option<usize>,
}

impl FlowState {
    /// Settled pages, skipping invalidated slots.
    pub fn settled_pages(&self) -> impl Iterator<Item = &Page> {
        self.pages.iter().filter_map(|page| page.as_ref())
    }
}

fn height(item: &MeasuredBlock) -> f64 {
    item.before + item.ends.last().copied().unwrap_or(0.0) + item.after
}

/// The first block on a page starts at the margin.
pub fn at_top(mut item: MeasuredBlock) -> MeasuredBlock {
    if item.space != 0.0 {
        item.before -= item.space;
        item.space = 0.0;
    }
    item
}

fn split(item: &MeasuredBlock, room: f64, first: bool) -> usize {
    let total = item.ends.len().saturating_sub(1);
    let fits = |k: usize| item.before + item.ends[k] + item.tail <= room;
    let allowed = |k: usize| match &item.breaks {
        None => true,
        Some(breaks) => breaks.get(k).copied().unwrap_or(false),
    };

    let least = item.least.max(WIDOW_LINES);
    let last_allowed = total as i64 - item.rest.max(WIDOW_LINES) as i64;
    if last_allowed >= least as i64 {
        for k in (least as i64..=last_allowed).rev() {
            let k = k as usize;
            if fits(k) && allowed(k) {
                return k;
            }
        }
    }
    if !first {
        return 0;
    }
    // Nothing else is on this page, so any progress beats none.
    for k in (1..total).rev() {
        if fits(k) && allowed(k) {
            return k;
        }
    }
    for k in 1..total {
        if allowed(k) {
            return k;
        }
    }
    0
}

/// Whether block `block` must share a page with the block after it.
fn binds(source: &impl FlowSource, block: usize) -> bool {
    source.keep(block).next || (block + 1 < source.count() && source.keep(block + 1).previous)
}

struct FillResult {
    used: f64,
    next: Option<Position>,
}

fn fill_page(source: &impl FlowSource, n: usize, position: Position) -> FillResult {
    let name = source.page(position.block);
    let sheet = source.setup().sheet(n, name);
    let room = sheet.room;
    let width = sheet.measure;
    let mut used = 0.0;

    for i in position.block..source.count() {
        if source.page(i) != name {
            return FillResult {
                used,
                next: Some(Position {
                    block: i,
                    offset: 0,
                }),
            };
        }
        let from = if i == position.block {
            position.offset
        } else {
            0
        };
        let mut item = source.measure(i, width, from);
        if i == position.block {
            item = at_top(item);
        }
        let item_height = height(&item);
        // Space below the last paragraph may hang past the margin.
        if used + item_height - item.after <= room {
            used += item_height;
            continue;
        }
        let first = i == position.block;
        let k = if source.keep(i).together && !first {
            0
        } else {
            split(&item, room - used, first)
        };
        if k > 0 {
            return FillResult {
                used: used + item.before + item.ends[k] + item.tail,
                next: Some(Position {
                    block: i,
                    offset: item.start(k),
                }),
            };
        }
        if first {
            return FillResult {
                used: item_height,
                next: Some(Position {
                    block: i + 1,
                    offset: 0,
                }),
            };
        }
        // Carry the blocks bound to this one (a heading before it, a figure
        // before its caption), but never empty the page.
        let mut lead = i;
        while lead > position.block + 1 && binds(source, lead - 1) {
            lead -= 1;
        }
        if lead - 1 == position.block && binds(source, position.block) {
            lead = i;
        }
        for j in lead..i {
            used -= height(&source.measure(j, width, 0));
        }
        return FillResult {
            used,
            next: Some(Position {
                block: lead,
                offset: 0,
            }),
        };
    }

    FillResult { used, next: None }
}

/// Lay out pages after blocks `[first, end)` changed.
///
/// `before` is the previous result, renumbered to the new blocks by
/// [`shift`]. Stops as soon as a page starts where it used to. After `budget`
/// pages it keeps the old tail and reports the first unsettled page as
/// `pending`. `budget: None` means unlimited.
pub fn reflow(
    source: &impl FlowSource,
    before: Option<&FlowState>,
    first: usize,
    end: usize,
    budget: Option<usize>,
) -> FlowState {
    let old: &[Option<Page>] = before.map_or(&[], |state| state.pages.as_slice());
    let settled = before.and_then(|state| state.pending).unwrap_or(old.len());
    let mut n = 0usize;
    while n + 1 < settled {
        let Some(next) = old.get(n + 1).and_then(|page| page.as_ref()) else {
            break;
        };
        if next.block < first || (next.block == first && next.offset == 0) {
            n += 1;
        } else {
            break;
        }
    }
    let start = n.min(settled).saturating_sub(1);
    run(source, before, start, end, budget)
}

/// Carry on from the first unsettled page.
pub fn resume(source: &impl FlowSource, before: &FlowState, budget: Option<usize>) -> FlowState {
    let start = before.pending.unwrap_or(0);
    run(source, Some(before), start, source.count(), budget)
}

fn run(
    source: &impl FlowSource,
    before: Option<&FlowState>,
    start_page: usize,
    end: usize,
    mut budget: Option<usize>,
) -> FlowState {
    let old: &[Option<Page>] = before.map_or(&[], |state| state.pages.as_slice());
    let settled = before.and_then(|state| state.pending).unwrap_or(old.len());
    let mut pages: Vec<Option<Page>> = old.iter().take(start_page).cloned().collect();
    let mut position = old.get(start_page).and_then(|page| page.as_ref()).map_or(
        Position {
            block: 0,
            offset: 0,
        },
        |page| Position {
            block: page.block,
            offset: page.offset,
        },
    );
    let mut n = start_page;

    loop {
        let fill = fill_page(source, n, position);
        pages.push(Some(Page {
            block: position.block,
            offset: position.offset,
            used: fill.used,
            name: source.page(position.block).map(str::to_string),
        }));
        let Some(next) = fill.next else {
            return FlowState {
                pages,
                pending: None,
            };
        };
        if next.block >= source.count() {
            return FlowState {
                pages,
                pending: None,
            };
        }
        if n + 1 < settled {
            if let Some(was) = old.get(n + 1).and_then(|page| page.as_ref()) {
                if next.block >= end && was.block == next.block && was.offset == next.offset {
                    pages.extend(old.iter().skip(n + 1).cloned());
                    return FlowState {
                        pages,
                        pending: before.and_then(|state| state.pending),
                    };
                }
            }
        }
        position = next;
        if let Some(remaining) = budget.as_mut() {
            *remaining = remaining.saturating_sub(1);
            if *remaining == 0 {
                let name = source.page(position.block);
                let sheet = source.setup().sheet(n + 1, name);
                let was = old.get(n + 1).and_then(|page| page.as_ref());
                let used = was.map_or(sheet.room, |page| page.used);
                let tail: Vec<Option<Page>> = old
                    .iter()
                    .skip(n + 2)
                    .cloned()
                    .map(|page| page.filter(|page| page.block > position.block))
                    .collect();
                pages.push(Some(Page {
                    block: position.block,
                    offset: position.offset,
                    used,
                    name: name.map(str::to_string),
                }));
                pages.extend(tail);
                return FlowState {
                    pages,
                    pending: Some(n + 1),
                };
            }
        }
        n += 1;
    }
}

/// Renumber pages after blocks `[first, old_end)` became
/// `[first, new_end)`.
///
/// Pages that began inside the change no longer have a meaningful start and
/// are marked as unsettled.
pub fn shift(state: &FlowState, first: usize, old_end: usize, new_end: usize) -> FlowState {
    let pages = state
        .pages
        .iter()
        .map(|page| {
            let Some(page) = page else {
                return None;
            };
            if page.block < first || (page.block == first && page.offset == 0 && new_end > first) {
                return Some(page.clone());
            }
            if page.block >= old_end {
                if new_end == old_end {
                    return Some(page.clone());
                }
                return Some(Page {
                    block: page.block - old_end + new_end,
                    ..page.clone()
                });
            }
            None
        })
        .collect();
    FlowState {
        pages,
        pending: state.pending,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template::Template;

    fn item(lines: usize, from: usize, line: f64) -> MeasuredBlock {
        MeasuredBlock {
            before: 0.0,
            space: 0.0,
            after: 0.0,
            tail: 0.0,
            ends: (0..=lines).map(|k| k as f64 * line).collect(),
            starts: (0..=lines).map(|k| from + k).collect(),
            least: 2,
            rest: 2,
            breaks: None,
            head: 0.0,
        }
    }

    struct TestSource {
        sizes: Vec<usize>,
        setup: PageSetup,
        headings: Vec<usize>,
        keeps: Vec<(usize, Keep)>,
        pages: Vec<Option<String>>,
        before: f64,
        space: f64,
        loose: bool,
    }

    impl TestSource {
        fn new(sizes: Vec<usize>, setup: PageSetup) -> Self {
            Self {
                sizes,
                setup,
                headings: Vec::new(),
                keeps: Vec::new(),
                pages: Vec::new(),
                before: 0.0,
                space: 0.0,
                loose: false,
            }
        }

        fn keeps(mut self, keeps: Vec<(usize, Keep)>) -> Self {
            self.keeps = keeps;
            self
        }

        fn headings(mut self, headings: Vec<usize>) -> Self {
            self.headings = headings;
            self
        }

        fn pages(mut self, pages: Vec<Option<&str>>) -> Self {
            self.pages = pages
                .into_iter()
                .map(|page| page.map(str::to_string))
                .collect();
            self
        }

        fn spaced(mut self, space: f64) -> Self {
            self.before = space;
            self.space = space;
            self
        }
    }

    impl FlowSource for TestSource {
        fn count(&self) -> usize {
            self.sizes.len()
        }

        fn setup(&self) -> &PageSetup {
            &self.setup
        }

        fn page(&self, block: usize) -> Option<&str> {
            self.pages.get(block).and_then(|page| page.as_deref())
        }

        fn keep(&self, block: usize) -> Keep {
            if let Some((_, keep)) = self.keeps.iter().find(|(at, _)| *at == block) {
                return *keep;
            }
            Keep {
                next: self.headings.contains(&block),
                ..Keep::NONE
            }
        }

        fn measure(&self, block: usize, _width: f64, from: usize) -> MeasuredBlock {
            let mut measured = item(self.sizes[block].saturating_sub(from), from, 100.0);
            measured.before = self.before;
            measured.space = self.space;
            if self.loose {
                measured.least = 1;
                measured.rest = 1;
            }
            measured
        }
    }

    fn default_setup() -> PageSetup {
        Template::parse("Body {}").unwrap().page
    }

    fn starts(state: &FlowState) -> Vec<(usize, usize)> {
        state
            .settled_pages()
            .map(|page| (page.block, page.offset))
            .collect()
    }

    #[test]
    fn named_pages_follow_content_and_break_where_name_changes() {
        let setup = Template::parse(
            "Body {} Page { size: A5; } Page 2 { size: A3; } Page Landscape { size: Letter; } Page Wide { orientation: landscape; }",
        )
        .unwrap()
        .page;
        let sections = [
            None,
            None,
            Some("Landscape"),
            Some("Landscape"),
            Some("Wide"),
            None,
            None,
        ];
        let plain = Template::parse("Body {} Page Wide { orientation: landscape; }")
            .unwrap()
            .page;
        let source = TestSource::new(vec![1; 7], plain).pages(sections.to_vec());
        let result = reflow(&source, None, 0, 7, None);
        let page_names: Vec<_> = result
            .settled_pages()
            .map(|page| (page.block, page.name.as_deref()))
            .collect();
        assert_eq!(
            page_names,
            vec![
                (0, None),
                (2, Some("Landscape")),
                (4, Some("Wide")),
                (5, None),
            ]
        );

        // Sanity check the sheet setup used above resolves sizes/orientations.
        assert_eq!(setup.sheet(1, Some("Landscape")).name, "Letterlandscape");
        assert_eq!(setup.sheet(0, Some("Wide")).name, "A5landscape");
        assert_eq!(setup.sheet(1, Some("Wide")).name, "A3landscape");
    }

    #[test]
    fn first_block_on_page_starts_at_margin() {
        let source = TestSource::new(vec![4, 4, 9, 1], default_setup()).spaced(100.0);
        let result = reflow(&source, None, 0, 4, None);
        assert_eq!(starts(&result), vec![(0, 0), (2, 0), (3, 0)]);
    }

    #[test]
    fn pages_keep_headings_with_text_and_leave_two_lines_on_each_side() {
        let source = TestSource::new(vec![8, 1, 4], default_setup()).headings(vec![1]);
        assert_eq!(
            starts(&reflow(&source, None, 0, 3, None)),
            vec![(0, 0), (1, 0)]
        );

        let source = TestSource::new(vec![7, 4], default_setup());
        assert_eq!(
            starts(&reflow(&source, None, 0, 2, None)),
            vec![(0, 0), (1, 2)]
        );

        let source = TestSource::new(vec![7, 3], default_setup());
        assert_eq!(
            starts(&reflow(&source, None, 0, 2, None)),
            vec![(0, 0), (1, 0)]
        );

        let source = TestSource::new(vec![20], default_setup());
        assert_eq!(
            starts(&reflow(&source, None, 0, 1, None)),
            vec![(0, 0), (0, 9), (0, 18)]
        );
    }

    // A4 portrait holds nine 100px lines per page in these tests.

    #[test]
    fn keep_previous_carries_the_figure_with_its_caption() {
        let caption = Keep {
            previous: true,
            ..Keep::NONE
        };
        // Block 1 is the figure, block 2 its caption, which does not fit.
        let plain = TestSource::new(vec![8, 1, 1], default_setup());
        assert_eq!(
            starts(&reflow(&plain, None, 0, 3, None)),
            vec![(0, 0), (2, 0)]
        );
        let kept = TestSource::new(vec![8, 1, 1], default_setup()).keeps(vec![(2, caption)]);
        assert_eq!(
            starts(&reflow(&kept, None, 0, 3, None)),
            vec![(0, 0), (1, 0)]
        );
    }

    #[test]
    fn keep_next_chains_heading_and_table_caption_onto_the_table() {
        let next = Keep {
            next: true,
            ..Keep::NONE
        };
        // Body, Heading, TableCaption, then a table that cannot split here.
        let source = TestSource::new(vec![6, 1, 1, 3], default_setup()).keeps(vec![
            (1, next),
            (2, next),
            (
                3,
                Keep {
                    together: true,
                    ..Keep::NONE
                },
            ),
        ]);
        assert_eq!(
            starts(&reflow(&source, None, 0, 4, None)),
            vec![(0, 0), (1, 0)]
        );
    }

    #[test]
    fn keep_together_moves_a_block_rather_than_splitting_it() {
        let source = TestSource::new(vec![6, 5], default_setup());
        assert_eq!(
            starts(&reflow(&source, None, 0, 2, None)),
            vec![(0, 0), (1, 3)]
        );
        let together = TestSource::new(vec![6, 5], default_setup()).keeps(vec![(
            1,
            Keep {
                together: true,
                ..Keep::NONE
            },
        )]);
        assert_eq!(
            starts(&reflow(&together, None, 0, 2, None)),
            vec![(0, 0), (1, 0)]
        );
        // A block taller than a page still splits once it starts the page.
        let tall = TestSource::new(vec![1, 12], default_setup()).keeps(vec![(
            1,
            Keep {
                together: true,
                ..Keep::NONE
            },
        )]);
        assert_eq!(
            starts(&reflow(&tall, None, 0, 2, None)),
            vec![(0, 0), (1, 0), (1, 9)]
        );
    }

    #[test]
    fn widows_and_orphans_need_two_lines_even_if_the_host_allows_one() {
        let mut source = TestSource::new(vec![8, 3], default_setup());
        source.loose = true;
        // One line would fit after block 0, but it would be an orphan.
        assert_eq!(
            starts(&reflow(&source, None, 0, 2, None)),
            vec![(0, 0), (1, 0)]
        );
        let mut source = TestSource::new(vec![5, 5], default_setup());
        source.loose = true;
        // Four lines fit, but that would leave a one-line widow.
        assert_eq!(
            starts(&reflow(&source, None, 0, 2, None)),
            vec![(0, 0), (1, 3)]
        );
    }

    #[test]
    fn table_rows_break_after_the_header_and_continuations_repeat_it() {
        // Header row 0 is 100px; rows 1..=12 are 100px each. A continuation
        // redraws the header and a "(continued)" label: 150px.
        let rows = 13;
        let table = MeasuredBlock {
            before: 0.0,
            space: 0.0,
            after: 0.0,
            tail: 0.0,
            ends: (0..=rows).map(|k| k as f64 * 100.0).collect(),
            starts: (0..=rows).collect(),
            least: 2,
            rest: 2,
            // A page may not start inside the header or before the first row.
            breaks: Some((0..=rows).map(|k| k >= 2).collect()),
            head: 150.0,
        };
        let rest = table.from_offset(9);
        assert_eq!(rest.before, 150.0);
        assert_eq!(rest.ends.len(), 5);
        assert_eq!(rest.start(0), 9);
        assert_eq!(table.from_offset(0), table);

        struct Tables(Vec<MeasuredBlock>, PageSetup);
        impl FlowSource for Tables {
            fn count(&self) -> usize {
                self.0.len()
            }
            fn setup(&self) -> &PageSetup {
                &self.1
            }
            fn page(&self, _block: usize) -> Option<&str> {
                None
            }
            fn measure(&self, block: usize, _width: f64, from: usize) -> MeasuredBlock {
                self.0[block].from_offset(from)
            }
        }
        let mut prose = item(1, 0, 100.0);
        prose.least = 1;
        prose.rest = 1;
        let source = Tables(vec![prose, table], default_setup());
        // Page 1: prose + header + 7 rows (900px); page 2: head (150) + rows
        // 8..=12 (500px).
        assert_eq!(
            starts(&reflow(&source, None, 0, 2, None)),
            vec![(0, 0), (1, 8)]
        );
    }

    #[test]
    fn keep_values_parse_like_word_flags() {
        assert_eq!(Keep::parse("none"), Ok(Keep::NONE));
        assert_eq!(
            Keep::parse("Next  together"),
            Ok(Keep {
                next: true,
                together: true,
                ..Keep::NONE
            })
        );
        assert_eq!(Keep::parse("previous").unwrap().text(), "previous");
        assert_eq!(
            Keep::parse("together next").unwrap().text(),
            "next together"
        );
        assert_eq!(Keep::NONE.text(), "none");
        for bad in ["", "sideways", "next next", "none next", "with-next"] {
            assert!(Keep::parse(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn oversize_first_block_still_makes_progress() {
        let mut source = TestSource::new(vec![1, 1], default_setup());
        source.before = 5000.0;
        source.space = 0.0;
        // A block taller than the page must still advance to the next block.
        let result = reflow(&source, None, 0, 2, None);
        assert_eq!(starts(&result), vec![(0, 0), (1, 0)]);
    }

    #[test]
    fn reflow_stops_when_a_later_page_starts_where_it_used_to() {
        let setup = default_setup();
        let source = TestSource::new(vec![4, 4, 4, 4], setup);
        let full = reflow(&source, None, 0, 4, None);
        // A tiny edit that does not change pagination reuses the old tail.
        let reused = reflow(&source, Some(&full), 0, 1, None);
        assert_eq!(reused, full);
    }

    #[test]
    fn budgeted_reflow_reports_pending_and_resume_matches_full_reflow() {
        let setup = default_setup();
        let source = TestSource::new(vec![3, 3, 3, 3, 3, 3], setup);
        let full = reflow(&source, None, 0, 6, None);
        let partial = reflow(&source, None, 0, 6, Some(1));
        assert_eq!(partial.pending, Some(1));
        assert!(partial.pages.len() > 1);
        let mut state = partial;
        while state.pending.is_some() {
            state = resume(&source, &state, Some(1));
        }
        assert_eq!(state, full);
    }

    #[test]
    fn shift_renumbers_and_invalidates_pages_inside_the_edit() {
        let page = |block| {
            Some(Page {
                block,
                offset: 0,
                used: 0.0,
                name: None,
            })
        };
        let state = FlowState {
            pages: vec![page(0), page(2), page(4), page(6)],
            pending: None,
        };
        // Pages at or after old_end move by delta.
        let shifted = shift(&state, 2, 4, 6);
        assert_eq!(
            shifted
                .settled_pages()
                .map(|page| page.block)
                .collect::<Vec<_>>(),
            vec![0, 2, 6, 8]
        );
        // Pages starting strictly inside [first, old_end) are invalidated.
        let shifted = shift(&state, 1, 4, 4);
        assert!(shifted.pages[0].is_some());
        assert!(shifted.pages[1].is_none());
        assert!(shifted.pages[2].is_some());
        // A page at first with offset 0 stays when content is inserted after first.
        let state_at_first = FlowState {
            pages: vec![page(0), page(2)],
            pending: None,
        };
        let shifted = shift(&state_at_first, 0, 0, 3);
        assert_eq!(
            shifted
                .settled_pages()
                .map(|page| page.block)
                .collect::<Vec<_>>(),
            vec![0, 5]
        );
    }

    #[test]
    fn incremental_reflow_matches_full_layout_across_random_edits() {
        let setup = Template::parse("Body {} Page 4 { orientation: landscape; }")
            .unwrap()
            .page;
        let mut seed: u64 = 3;
        let mut random = |n: usize| -> usize {
            seed = (seed * 48271) % 2147483647;
            (seed % n as u64) as usize
        };
        let headings = [3usize, 4, 20, 41];

        for _ in 0..200 {
            let mut sizes: Vec<usize> = (0..60).map(|_| 1 + random(7)).collect();
            let make = |sizes: &[usize]| {
                TestSource::new(sizes.to_vec(), setup.clone())
                    .headings(headings.to_vec())
                    .keeps(vec![
                        (
                            7,
                            Keep {
                                previous: true,
                                ..Keep::NONE
                            },
                        ),
                        (
                            12,
                            Keep {
                                together: true,
                                ..Keep::NONE
                            },
                        ),
                        (
                            30,
                            Keep {
                                next: true,
                                together: true,
                                ..Keep::NONE
                            },
                        ),
                        (
                            31,
                            Keep {
                                previous: true,
                                ..Keep::NONE
                            },
                        ),
                    ])
            };
            let mut state = reflow(&make(&sizes), None, 0, 60, Some(2));
            for _ in 0..6 {
                let first = random(sizes.len());
                let old_end = (sizes.len()).min(first + random(4));
                let added: Vec<usize> = (0..random(4)).map(|_| 1 + random(12)).collect();
                if sizes.len() - (old_end - first) + added.len() == 0 {
                    continue;
                }
                sizes.splice(first..old_end, added.iter().copied());
                let end = first + added.len();
                let next = make(&sizes);
                let delta = end != old_end;
                let (shift_old, shift_new) = if delta {
                    (1_000_000_000, 1_000_000_000)
                } else {
                    (old_end, end)
                };
                let shifted = shift(&state, first, shift_old, shift_new);
                let end_bound = if delta { sizes.len() } else { end };
                state = reflow(&next, Some(&shifted), first, end_bound, Some(1 + random(3)));
                if random(2) != 0 {
                    while state.pending.is_some() {
                        state = resume(&next, &state, Some(1));
                    }
                }
            }
            let last = make(&sizes);
            while state.pending.is_some() {
                state = resume(&last, &state, Some(3));
            }
            assert_eq!(state, reflow(&last, None, 0, sizes.len(), None));
        }
    }

    #[test]
    fn renumbering_after_insertion_keeps_later_pages() {
        let mut seed: u64 = 11;
        let mut random = |n: usize| -> usize {
            seed = (seed * 48271) % 2147483647;
            (seed % n as u64) as usize
        };
        let setup = default_setup();
        for _ in 0..120 {
            let mut sizes: Vec<usize> = (0..80).map(|_| 1 + random(9)).collect();
            let mut sections: Vec<Option<&'static str>> = (0..80)
                .map(|i| if i % 23 > 17 { Some("Landscape") } else { None })
                .collect();
            let make = |sizes: &[usize], sections: &[Option<&'static str>]| {
                TestSource::new(sizes.to_vec(), setup.clone()).pages(sections.to_vec())
            };
            let mut state = reflow(&make(&sizes, &sections), None, 0, 80, None);
            let first = random(80);
            let old_end = 80.min(first + random(3));
            let added: Vec<usize> = (0..random(3)).map(|_| 1 + random(9)).collect();
            let added_sections: Vec<Option<&'static str>> = added
                .iter()
                .map(|_| {
                    if random(2) != 0 {
                        Some("Landscape")
                    } else {
                        None
                    }
                })
                .collect();
            sizes.splice(first..old_end, added.iter().copied());
            sections.splice(first..old_end, added_sections);
            let end = first + added.len();
            let next = make(&sizes, &sections);
            let shifted = shift(&state, first, old_end, end);
            state = reflow(&next, Some(&shifted), first, end, Some(2));
            while state.pending.is_some() {
                state = resume(&next, &state, Some(2));
            }
            assert_eq!(state, reflow(&next, None, 0, sizes.len(), None));
        }
    }
}
