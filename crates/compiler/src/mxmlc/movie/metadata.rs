//! SWF `Metadata` RDF: the `MetadataConfiguration` port.
//!
//! Java counterpart: `flex2.compiler.common.MetadataConfiguration`. The
//! `<metadata>` block in a config file maps to the same `metadata.*`
//! options as the CLI (`title`, `description`, `publisher`, `creator`,
//! `contributor`, `language`, `date`, `localized-title`,
//! `localized-description`). Each option overrides the config value of the
//! *same option*: a command-line publisher replaces the config publisher
//! set while a command-line localized title is added next to the config
//! `title` (`x-default`) in the same RDF map. `-raw-metadata` wins
//! verbatim (`Configuration.getMetadata`: `metadata != null ? metadata:
//! metadataConfiguration.toString()`).
//!
//! Render order and escaping mirror `MetadataConfiguration.toString`:
//! format, title, description, publishers, creators, contributors,
//! languages, date; set-backed categories sort (`TreeSet`), and a value
//! containing `<` or `>` is CDATA-wrapped.

use ash_ast::xml::XmlNode;
use ash_print::xml::{element, print_node_with_options};

/// Language → text map (`localizedTitles`/`localizedDescriptions`).
pub type Localized = Vec<(String, String)>;

/// `MetadataConfiguration` state (config + CLI merged).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MetadataConfig {
    /// `-metadata.title` (map key `x-default`).
    pub title: Option<String>,
    /// `-metadata.localized-title` entries.
    pub localized_titles: Localized,
    /// `-metadata.description` (map key `x-default`).
    pub description: Option<String>,
    /// `-metadata.localized-description` entries.
    pub localized_descriptions: Localized,
    pub publishers: Vec<String>,
    pub creators: Vec<String>,
    pub contributors: Vec<String>,
    pub languages: Vec<String>,
    pub date: Option<String>,
    /// `-raw-metadata` / config `raw-metadata`: verbatim payload.
    pub raw: Option<String>,
}

impl MetadataConfig {
    /// `MetadataConfiguration.isSet()`: no category and no date is unset
    /// (the SWF then keeps its caller-supplied/default template).
    #[must_use]
    pub fn is_set(&self) -> bool {
        self.title.is_some()
            || !self.localized_titles.is_empty()
            || self.description.is_some()
            || !self.localized_descriptions.is_empty()
            || !self.publishers.is_empty()
            || !self.creators.is_empty()
            || !self.contributors.is_empty()
            || !self.languages.is_empty()
            || self.date.is_some()
    }

    /// `cfgLocalizedTitle`: store under the language key, replacing a
    /// previous value for that language.
    pub fn set_localized_title(&mut self, lang: &str, text: &str) {
        set_localized(&mut self.localized_titles, lang, text);
    }

    /// `cfgLocalizedDescription`.
    pub fn set_localized_description(&mut self, lang: &str, text: &str) {
        set_localized(&mut self.localized_descriptions, lang, text);
    }

    /// Overlay command-line values: each option the CLI set replaces the
    /// config value of that option (the reference suppresses a config
    /// default when the command line supplies the same variable).
    pub fn overlay(&mut self, cli: &Self) {
        if cli.title.is_some() {
            self.title.clone_from(&cli.title);
        }
        if !cli.localized_titles.is_empty() {
            self.localized_titles.clone_from(&cli.localized_titles);
        }
        if cli.description.is_some() {
            self.description.clone_from(&cli.description);
        }
        if !cli.localized_descriptions.is_empty() {
            self.localized_descriptions
                .clone_from(&cli.localized_descriptions);
        }
        for (dst, src) in [
            (&mut self.publishers, &cli.publishers),
            (&mut self.creators, &cli.creators),
            (&mut self.contributors, &cli.contributors),
            (&mut self.languages, &cli.languages),
        ] {
            if !src.is_empty() {
                dst.clone_from(src);
            }
        }
        if cli.date.is_some() {
            self.date.clone_from(&cli.date);
        }
        if cli.raw.is_some() {
            self.raw.clone_from(&cli.raw);
        }
    }

    /// Final payload for the movie: `raw-metadata` verbatim, else the
    /// rendered RDF when any category is set, else `None` (caller keeps
    /// its default template).
    #[must_use]
    pub fn payload(&self, today: &str) -> Option<String> {
        if let Some(raw) = &self.raw {
            return Some(raw.clone());
        }
        if !self.is_set() {
            return None;
        }
        Some(self.render(today))
    }

    /// Config payload overlaid by the command line, rendered for `today`
    /// (`None` = no `Metadata` tag at all).
    #[must_use]
    pub fn resolve_payload(config: &Self, cli: &Self, today: &str) -> Option<String> {
        let mut merged = config.clone();
        merged.overlay(cli);
        merged.payload(today)
    }

    /// `MetadataConfiguration.toString`.
    #[must_use]
    pub fn render(&self, today: &str) -> String {
        let options = options();
        let mut children: Vec<XmlNode<String>> = vec![element(
            "dc:format",
            &[],
            vec![ash_print::xml::text("application/x-shockwave-flash")],
            &options,
        )];
        let title = map_with_default(self.title.as_ref(), &self.localized_titles);
        if let Some(node) = localized_node("dc:title", &title, &options) {
            children.push(node);
        }
        let description = map_with_default(self.description.as_ref(), &self.localized_descriptions);
        if let Some(node) = localized_node("dc:description", &description, &options) {
            children.push(node);
        }
        for (tag, values) in [
            ("dc:publisher", &self.publishers),
            ("dc:creator", &self.creators),
            ("dc:contributor", &self.contributors),
            ("dc:language", &self.languages),
        ] {
            let mut sorted = values.clone();
            sorted.sort();
            for value in sorted {
                children.push(value_node(tag, &value, &options));
            }
        }
        let date = self.date.as_deref().unwrap_or(today);
        children.push(value_node("dc:date", date, &options));
        let node = element(
            "rdf:RDF",
            &[("xmlns:rdf", "http://www.w3.org/1999/02/22-rdf-syntax-ns#")],
            vec![element(
                "rdf:Description",
                &[
                    ("rdf:about", ""),
                    ("xmlns:dc", "http://purl.org/dc/elements/1.1"),
                ],
                children,
                &options,
            )],
            &options,
        );
        print_node_with_options(&node, &|_: &String| ash_doc_ir::Doc::empty(), &options).render(
            &ash_doc_ir::RenderOptions {
                max_width: usize::MAX,
                ..ash_doc_ir::RenderOptions::default()
            },
        )
    }
}

/// Merge the plain (`x-default`) option with the localized entries.
fn map_with_default(default: Option<&String>, localized: &Localized) -> Localized {
    let mut out = Vec::with_capacity(localized.len() + 1);
    if let Some(text) = default {
        out.push(("x-default".to_string(), text.clone()));
    }
    out.extend(localized.iter().cloned());
    out
}

fn set_localized(map: &mut Localized, lang: &str, text: &str) {
    if let Some(slot) = map.iter_mut().find(|(key, _)| key == lang) {
        slot.1 = text.to_string();
    } else {
        map.push((lang.to_string(), text.to_string()));
    }
}

/// `dc:title` / `dc:description`: a lone `x-default` renders plain; any
/// other map renders an `rdf:Alt` list. Java iterates a `HashMap`
/// (`MetadataConfiguration.java:72-77` / `:88-94`, `localizedTitles` /
/// `localizedDescriptions` are `HashMap<String,String>`), so `rdf:li`
/// order has no Java contract; XMP/RDF `Alt` is a language alternative
/// container selected by `xml:lang`. We emit in insertion order
/// (`x-default` first by construction) and the comparator masks
/// `rdf:Alt` li ordering (`RDF-ALT-ORDER`).
fn localized_node(
    tag: &str,
    values: &Localized,
    options: &ash_print::xml::XmlPrintOptions,
) -> Option<XmlNode<String>> {
    if values.is_empty() {
        return None;
    }
    if values.len() == 1 && values[0].0 == "x-default" {
        return Some(value_node(tag, &values[0].1, options));
    }
    let items: Vec<XmlNode<String>> = values
        .iter()
        .map(|(lang, text)| {
            element(
                "rdf:li",
                &[("xml:lang", lang.as_str())],
                vec![content_node(text)],
                options,
            )
        })
        .collect();
    Some(element(
        tag,
        &[],
        vec![element("rdf:Alt", &[], items, options)],
        options,
    ))
}

fn value_node(
    tag: &str,
    value: &str,
    options: &ash_print::xml::XmlPrintOptions,
) -> XmlNode<String> {
    element(tag, &[], vec![content_node(value)], options)
}

/// `MetadataConfiguration.f`: trim, CDATA-wrap when the text carries markup.
fn content_node(value: &str) -> XmlNode<String> {
    let trimmed = value.trim();
    if trimmed.contains('<') || trimmed.contains('>') {
        ash_print::xml::cdata(trimmed)
    } else {
        ash_print::xml::text(trimmed)
    }
}

fn options() -> ash_print::xml::XmlPrintOptions {
    let mut options = ash_print::xml::XmlPrintOptions::standalone();
    options.attribute_quote = Some('\'');
    options
}
