//! Typed asset metadata (S5 `Assets` group): movie assets,
//! `[Embed]` declarations, generated embed classes, resource
//! bundles, and license requirements.

use flex_ids::{QName, Symbol};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::GeneratedKind;

/// Asset-side unit metadata.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Assets {
    /// Movie assets this unit registers (mirrors
    /// `CompilationUnit.getAssets()` as the FXG transcoder uses it):
    /// the component class bound to the payload the linker
    /// transcodes into a SWF symbol.
    pub assets: Vec<UnitAsset>,
    /// `[Embed]` assets the unit declares (flex-as3 `EmbedAsset`), in
    /// source order; the linker transcodes them into the movie.
    pub embeds: Vec<UnitEmbed>,
    /// Generated embed asset classes the driver compiles as extra
    /// units, each with its creation-site [`GeneratedKind`].
    pub embed_classes: Vec<UnitEmbedClass>,
    /// Resource bundle names from `[ResourceBundle("…")]` metadata
    /// (mirrors `CompilationUnit.resourceBundleHistory`).
    pub resource_bundle_history: Vec<QName>,
    /// Resolved resource-bundle definitions (`resourceBundles`),
    /// filled by `checkResourceBundles`
    /// (`CompilerAPI.java:4370-4393`).
    pub resource_bundles: Vec<QName>,
    /// `[RequiresLicense]` requirements (`licensedClassReqs`).
    pub licensed_class_reqs: Vec<LicensedClassReq>,
}

impl Assets {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Record a resource bundle name once.
    pub fn add_resource_bundle(&mut self, name: QName) {
        if !self.resource_bundle_history.contains(&name) {
            self.resource_bundle_history.push(name);
        }
    }

    /// Record a `[RequiresLicense]` requirement once (mirrors
    /// `CompilationUnit.licensedClassReqs.put`).
    pub fn add_license_req(&mut self, id: String, handler: QName) {
        if !self.licensed_class_reqs.iter().any(|req| req.id == id) {
            self.licensed_class_reqs
                .push(LicensedClassReq { id, handler });
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.assets.is_empty()
            && self.embeds.is_empty()
            && self.embed_classes.is_empty()
            && self.resource_bundle_history.is_empty()
            && self.resource_bundles.is_empty()
            && self.licensed_class_reqs.is_empty()
    }
}

/// One `[RequiresLicense]` requirement: license id plus the handler
/// class that must resolve (`licensedClassReqs` value).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LicensedClassReq {
    pub id: String,
    pub handler: QName,
}

/// One generated embed asset class source (`EmbedEvaluator` carrier):
/// qualified class name, inline AS3 source, and the creation-site
/// role the prelink stamps on the compiled unit's `Source`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitEmbedClass {
    pub qname: QName,
    pub code: String,
    pub kind: GeneratedKind,
}

/// One `[Embed]` asset a unit declares: the synthetic class its
/// variable is bound to, and the ordered `[Embed]` args (`source`
/// first, then `symbol` when present, then the rest).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitEmbed {
    pub class_name: QName,
    pub args: Vec<(Symbol, String)>,
}

/// One movie asset a unit contributes: the class name the symbol
/// binds to (`SymbolClass`), the MIME the linker routes on, and the
/// raw source bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitAsset {
    pub class_name: QName,
    pub mime: String,
    pub bytes: Vec<u8>,
    /// Images the payload names (`BitmapFill` `@Embed` sources), read
    /// beside the asset's source file.
    pub images: Vec<UnitImage>,
}

/// One image a movie asset references: the key as written in the
/// source (`a.png` for `@Embed('a.png')`) and the raw file bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitImage {
    pub source: PathBuf,
    pub bytes: Vec<u8>,
}
