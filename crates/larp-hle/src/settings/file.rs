//! The settings file: an ini of `key = value` lines under `[section]`
//! headers, with `;` or `#` comments. Kept as its lines, so that a value
//! changed from the menu replaces only the value and every comment stays.

use larp_game::settings::{Page, Setting, When};

pub(super) struct File {
    bom: bool,
    newline: &'static str,
    lines: Vec<String>,
}

/// One `key = value` line: its number (from 1), the key and the value,
/// trimmed, without an inline comment.
pub(super) struct Entry<'a> {
    pub(super) line: usize,
    pub(super) key: &'a str,
    pub(super) value: &'a str,
}

/// The key and the byte range of its value, excluding whitespace and comments.
fn entry(line: &str) -> Option<(&str, std::ops::Range<usize>)> {
    let t = line.trim_start();
    if t.is_empty() || t.starts_with([';', '#', '[']) {
        return None;
    }
    let (key, value) = t.split_once('=')?;
    let value = value.trim_start();
    let start = line.len() - value.len();
    let value = value.split([';', '#']).next()?.trim_end();
    Some((key.trim(), start..start + value.len()))
}

/// The section a page's options are in.
pub(super) fn section(page: Page) -> &'static str {
    match page {
        Page::Picture => "picture",
        Page::Engine => "engine",
        Page::Controller => "controller",
    }
}

impl File {
    pub(super) fn parse(text: &str) -> File {
        let bom = text.starts_with('\u{feff}');
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        File {
            bom,
            newline: if text.contains("\r\n") { "\r\n" } else { "\n" },
            lines: text.lines().map(str::to_owned).collect(),
        }
    }

    /// Lines that are not entries, comments, blank or a section header.
    pub(super) fn strays(&self) -> impl Iterator<Item = usize> + '_ {
        self.lines.iter().enumerate().filter_map(|(i, l)| {
            let t = l.trim();
            let plain = t.is_empty()
                || t.starts_with([';', '#'])
                || (t.starts_with('[') && t.ends_with(']'));
            (!plain && entry(l).is_none()).then_some(i + 1)
        })
    }

    pub(super) fn entries(&self) -> impl Iterator<Item = Entry<'_>> {
        self.lines.iter().enumerate().filter_map(|(i, l)| {
            entry(l).map(|(key, value)| Entry {
                line: i + 1,
                key,
                value: &l[value],
            })
        })
    }

    /// Update the last occurrence in place. Append missing keys to their
    /// section and missing sections to the end of the file.
    pub(super) fn set(&mut self, key: &str, value: &str, page: Page) {
        for line in self.lines.iter_mut().rev() {
            if let Some((k, range)) = entry(line)
                && k == key
            {
                line.replace_range(range, value);
                return;
            }
        }
        let line = format!("{key} = {value}");
        let header = format!("[{}]", section(page));
        match self.lines.iter().position(|l| l.trim() == header) {
            Some(start) => {
                // After the section's last entry, or its header.
                let end = self.lines[start + 1..]
                    .iter()
                    .position(|l| l.trim().starts_with('['))
                    .map_or(self.lines.len(), |n| start + 1 + n);
                let after = (start + 1..end)
                    .rev()
                    .find(|&i| entry(&self.lines[i]).is_some())
                    .unwrap_or(start);
                self.lines.insert(after + 1, line);
            }
            None => {
                self.lines.push(String::new());
                self.lines.push(header);
                self.lines.push(line);
            }
        }
    }

    /// Removes the lines of keys that `known` refuses, and names those keys.
    pub(super) fn drop_unknown(&mut self, known: impl Fn(&str) -> bool) -> Vec<String> {
        let mut dropped = Vec::new();
        self.lines.retain(|line| match entry(line) {
            Some((key, _)) if !known(key) => {
                dropped.push(key.to_owned());
                false
            }
            _ => true,
        });
        dropped
    }

    /// Puts the name of the choice where a line says `default`. True if a line changed.
    pub(super) fn name_defaults(&mut self, choice: impl Fn(&str) -> Option<&'static str>) -> bool {
        let mut changed = false;
        for line in &mut self.lines {
            if let Some((key, range)) = entry(line)
                && line[range.clone()].eq_ignore_ascii_case("default")
                && let Some(text) = choice(key)
            {
                line.replace_range(range, text);
                changed = true;
            }
        }
        changed
    }

    pub(super) fn text(&self) -> String {
        let mut text = String::from(if self.bom { "\u{feff}" } else { "" });
        text.push_str(&self.lines.join(self.newline));
        text.push_str(self.newline);
        text
    }
}

/// Whether `default` says more than one of the choices: it follows the card or another setting.
fn takes_default(setting: &Setting) -> bool {
    setting.page != Page::Engine && super::start_choice(setting).is_none()
}

/// The values an option takes, for its comment and for a warning.
pub(super) fn values(setting: &Setting) -> String {
    let numbers: Vec<Option<i64>> = setting
        .choices
        .iter()
        .map(|c| c.text.trim_end_matches('%').parse::<i64>().ok().filter(|&n| n as f64 == c.value))
        .collect();
    let consecutive = numbers.len() > 4
        && numbers.iter().all(Option::is_some)
        && numbers
            .windows(2)
            .all(|w| w[1].unwrap() == w[0].unwrap() + 1);
    if consecutive {
        return format!(
            "{}{} to {}",
            if takes_default(setting) { "default, " } else { "" },
            setting.choices[0].text,
            setting.choices[setting.choices.len() - 1].text
        );
    }
    let own = takes_default(setting).then_some("default");
    own.into_iter().chain(setting.choices.iter().map(|c| c.text)).collect::<Vec<_>>().join(", ")
}

/// When a change takes effect, as the file's comments and the menu say it.
pub(super) fn when(when: When) -> String {
    match when {
        When::Now => "Takes effect at once.".into(),
        When::Reset => "Takes effect at once: the title makes its renderer's resources again.".into(),
        When::Start(why) => format!("Takes effect at the next start ({why})."),
    }
}

/// The file as it is written when there is none: every option at the choice it starts with, and each
/// engine tweak at the console's level. An option that follows the card or another setting has no line.
pub(super) fn default_text(console_level: impl Fn(&str) -> Option<&'static str>) -> String {
    let mut out = String::from(
        "; The compatibility layer's settings for this title: the title's graphics settings, which the
; console build has no menu for, and the layer's own options.
;
; Every line holds the value in use. An option without a line follows your graphics card or another
; setting. The menu over the game (F10) shows the same options and writes each change here at once,
; keeping these comments. An environment variable that sets the same thing (each option's comment
; names it) wins over this file. Values not listed are reported in the log and ignored. Unknown keys
; are removed.
",
    );
    for page in [Page::Picture, Page::Controller, Page::Engine] {
        out.push('\n');
        match page {
            Page::Picture => out.push_str("; Settings whose effect was read in the title's code.\n"),
            Page::Controller => out.push_str("; The controller: the DualSense, as the PS5 version has it, and what each\n; button presses while you play.\n"),
            Page::Engine => out.push_str(
                "; Engine tweaks: the title's own graphics settings, which its console menu does not show.\n\
                 ; Quality levels: low, medium, high, ultra.\n",
            ),
        }
        out.push_str(&format!("[{}]\n", section(page)));
        for s in super::definitions().filter(|s| s.page == page && !s.at_launch()) {
            out.push('\n');
            out.push_str(&format!("; {}. {}\n", s.label, s.about));
            let mut tail = format!("Values: {}. {}", values(s), when(s.when));
            if let Some(var) = s.env {
                tail.push_str(&format!(" {var} wins over it."));
            }
            out.push_str(&format!("; {tail}\n"));
            match console_level(s.key).or_else(|| super::start_choice(s)) {
                Some(value) => out.push_str(&format!("{} = {value}\n", s.key)),
                None => out.push_str(&format!("; Not set. Add `{} = ` and a value to choose one.\n", s.key)),
            }
        }
    }
    out
}
