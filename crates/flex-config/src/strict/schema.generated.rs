// Generated from Apache Flex 4.16.1 Java config classes by tools/scrape_schema.py.
// CommandLineConfiguration (mxmlc) reflection tree: cfg setters -> vars,
// getXxxConfiguration() -> child configs. Count/names/types from getXxxInfo()
// and setter signatures (ConfigurationBuffer.getVarArgCount/getVarArgName,
// ConfigurationInfo.getArgCount/getArgName/getArgType). DO NOT EDIT.
pub(crate) const SCHEMA: &[(&str, i32, &[&str], &[&str])] = &[
    ("benchmark", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/Configuration.java:375 (getInfo flex2/compiler/common/Configuration.java:380)
    ("benchmark-compiler-details", 1, &["Int"], &["Int"]), // flex2/compiler/common/Configuration.java:404 (getInfo flex2/compiler/common/Configuration.java:410)
    ("benchmark-time-filter", 1, &["Long"], &["Long"]), // flex2/compiler/common/Configuration.java:438 (getInfo flex2/compiler/common/Configuration.java:444)
    ("broker-local-connection", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/Configuration.java:1181
    ("broker-product-manager", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/Configuration.java:1197
    ("compiler.accessible", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/CompilerConfiguration.java:377
    ("compiler.actionscript-file-encoding", 1, &["Str"], &["Str"]), // flex2/compiler/common/CompilerConfiguration.java:399
    ("compiler.adjust-opdebugline", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/CompilerConfiguration.java:416 (getInfo flex2/compiler/common/CompilerConfiguration.java:421)
    ("compiler.advanced-telemetry", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/CompilerConfiguration.java:3276
    (
        "compiler.allow-duplicate-default-style-declarations",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/CompilerConfiguration.java:3217 (getInfo flex2/compiler/common/CompilerConfiguration.java:3222)
    (
        "compiler.allow-source-path-overlap",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/CompilerConfiguration.java:443 (getInfo flex2/compiler/common/CompilerConfiguration.java:448)
    (
        "compiler.archive-classes-and-assets",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/CompilerConfiguration.java:3107 (getInfo flex2/compiler/common/CompilerConfiguration.java:3112)
    ("compiler.as3", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/CompilerConfiguration.java:465 (getInfo flex2/compiler/common/CompilerConfiguration.java:470)
    ("compiler.compress", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/CompilerConfiguration.java:704
    ("compiler.conservative", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/CompilerConfiguration.java:627 (getInfo flex2/compiler/common/CompilerConfiguration.java:632)
    ("compiler.context-root", 1, &["context-path"], &["Str"]), // flex2/compiler/common/CompilerConfiguration.java:663 (getInfo flex2/compiler/common/CompilerConfiguration.java:668)
    ("compiler.debug", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/CompilerConfiguration.java:693
    ("compiler.defaults-css-files", -1, &["filename"], &["Str"]), // flex2/compiler/common/CompilerConfiguration.java:2220 (getInfo flex2/compiler/common/CompilerConfiguration.java:2246)
    ("compiler.defaults-css-url", 1, &["Str"], &["Str"]), // flex2/compiler/common/CompilerConfiguration.java:731 (getInfo flex2/compiler/common/CompilerConfiguration.java:738)
    ("compiler.define", 2, &["name", "value"], &["Str", "Str"]), // flex2/compiler/common/CompilerConfiguration.java:567 (getInfo flex2/compiler/common/CompilerConfiguration.java:606)
    (
        "compiler.disable-incremental-optimizations",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/CompilerConfiguration.java:1815 (getInfo flex2/compiler/common/CompilerConfiguration.java:1819)
    ("compiler.doc", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/CompilerConfiguration.java:754 (getInfo flex2/compiler/common/CompilerConfiguration.java:759)
    (
        "compiler.enable-runtime-design-layers",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/CompilerConfiguration.java:1131
    (
        "compiler.enable-swc-version-filtering",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/CompilerConfiguration.java:1152 (getInfo flex2/compiler/common/CompilerConfiguration.java:1157)
    ("compiler.es", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/CompilerConfiguration.java:774 (getInfo flex2/compiler/common/CompilerConfiguration.java:779)
    (
        "compiler.extensions.extension",
        -1,
        &["extension", "parameters"],
        &["Str"],
    ), // flex2/compiler/extensions/ExtensionsConfiguration.java:90 (getInfo flex2/compiler/extensions/ExtensionsConfiguration.java:123)
    (
        "compiler.external-library-path",
        -1,
        &["path-element"],
        &["Str"],
    ), // flex2/compiler/common/CompilerConfiguration.java:802 (getInfo flex2/compiler/common/CompilerConfiguration.java:822)
    (
        "compiler.fonts.advanced-anti-aliasing",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/FontsConfiguration.java:130
    ("compiler.fonts.flash-type", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/FontsConfiguration.java:103 (getInfo flex2/compiler/common/FontsConfiguration.java:108)
    (
        "compiler.fonts.languages.language-range",
        2,
        &["lang", "range"],
        &["Str", "Str"],
    ), // flex2/compiler/common/FontsConfiguration.java:154 (getInfo flex2/compiler/common/FontsConfiguration.java:159)
    (
        "compiler.fonts.local-font-paths",
        -1,
        &["path-element"],
        &["Str"],
    ), // flex2/compiler/common/FontsConfiguration.java:209 (getInfo flex2/compiler/common/FontsConfiguration.java:231)
    ("compiler.fonts.local-fonts-snapshot", 1, &["Str"], &["Str"]), // flex2/compiler/common/FontsConfiguration.java:187 (getInfo flex2/compiler/common/FontsConfiguration.java:192)
    ("compiler.fonts.managers", -1, &["manager-class"], &["Str"]), // flex2/compiler/common/FontsConfiguration.java:254 (getInfo flex2/compiler/common/FontsConfiguration.java:259)
    ("compiler.fonts.max-cached-fonts", 1, &["Str"], &["Str"]), // flex2/compiler/common/FontsConfiguration.java:281 (getInfo flex2/compiler/common/FontsConfiguration.java:286)
    ("compiler.fonts.max-glyphs-per-face", 1, &["Str"], &["Str"]), // flex2/compiler/common/FontsConfiguration.java:302
    (
        "compiler.generate-abstract-syntax-tree",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/CompilerConfiguration.java:3134 (getInfo flex2/compiler/common/CompilerConfiguration.java:3144)
    ("compiler.headless-server", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/CompilerConfiguration.java:892 (getInfo flex2/compiler/common/CompilerConfiguration.java:897)
    ("compiler.include-libraries", -1, &["library"], &["Str"]), // flex2/compiler/common/CompilerConfiguration.java:913 (getInfo flex2/compiler/common/CompilerConfiguration.java:921)
    ("compiler.incremental", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/CompilerConfiguration.java:958
    ("compiler.isolate-styles", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/CompilerConfiguration.java:3185 (getInfo flex2/compiler/common/CompilerConfiguration.java:3190)
    ("compiler.java-profiler-class", 1, &["Str"], &["Str"]), // flex2/compiler/common/CompilerConfiguration.java:3239 (getInfo flex2/compiler/common/CompilerConfiguration.java:3249)
    ("compiler.keep-all-type-selectors", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/CompilerConfiguration.java:981 (getInfo flex2/compiler/common/CompilerConfiguration.java:986)
    ("compiler.keep-as3-metadata", -1, &["name"], &["Str"]), // flex2/compiler/common/CompilerConfiguration.java:1002 (getInfo flex2/compiler/common/CompilerConfiguration.java:1036)
    (
        "compiler.keep-generated-actionscript",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/CompilerConfiguration.java:1074 (getInfo flex2/compiler/common/CompilerConfiguration.java:1079)
    (
        "compiler.keep-generated-signatures",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/CompilerConfiguration.java:1099 (getInfo flex2/compiler/common/CompilerConfiguration.java:1104)
    ("compiler.library-path", -1, &["path-element"], &["Str"]), // flex2/compiler/common/CompilerConfiguration.java:1196 (getInfo flex2/compiler/common/CompilerConfiguration.java:1203)
    ("compiler.local-fonts-snapshot", 1, &["Str"], &["Str"]), // flex2/compiler/common/CompilerConfiguration.java:1279 (getInfo flex2/compiler/common/CompilerConfiguration.java:1296)
    ("compiler.locale", -1, &["locale-element"], &["Str"]), // flex2/compiler/common/CompilerConfiguration.java:1249 (getInfo flex2/compiler/common/CompilerConfiguration.java:1254)
    ("compiler.memory-usage-factor", 1, &["Int"], &["Int"]), // flex2/compiler/common/CompilerConfiguration.java:1319 (getInfo flex2/compiler/common/CompilerConfiguration.java:1324)
    ("compiler.minimum-supported-version", 1, &["Str"], &["Str"]), // flex2/compiler/common/CompilerConfiguration.java:1418
    ("compiler.mobile", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/CompilerConfiguration.java:1375
    (
        "compiler.mxml.compatibility-version",
        1,
        &["version"],
        &["Str"],
    ), // flex2/compiler/common/MxmlConfiguration.java:118 (getInfo flex2/compiler/common/MxmlConfiguration.java:187)
    (
        "compiler.mxml.minimum-supported-version",
        1,
        &["Str"],
        &["Str"],
    ), // flex2/compiler/common/MxmlConfiguration.java:220
    (
        "compiler.mxml.qualified-type-selectors",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/MxmlConfiguration.java:303 (getInfo flex2/compiler/common/MxmlConfiguration.java:308)
    (
        "compiler.namespaces.namespace",
        -1,
        &["uri", "manifest"],
        &["Str"],
    ), // flex2/compiler/common/NamespacesConfiguration.java:106 (getInfo flex2/compiler/common/NamespacesConfiguration.java:154)
    ("compiler.omit-trace-statements", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/CompilerConfiguration.java:1454
    ("compiler.optimize", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/CompilerConfiguration.java:1480
    ("compiler.preloader", 1, &["Str"], &["Str"]), // flex2/compiler/common/CompilerConfiguration.java:1496
    (
        "compiler.report-invalid-styles-as-warnings",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/CompilerConfiguration.java:1667
    (
        "compiler.report-missing-required-skin-parts-as-warnings",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/CompilerConfiguration.java:1687 (getInfo flex2/compiler/common/CompilerConfiguration.java:1692)
    ("compiler.resource-hack", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/CompilerConfiguration.java:1515 (getInfo flex2/compiler/common/CompilerConfiguration.java:1520)
    ("compiler.services", 1, &["filename"], &["Str"]), // flex2/compiler/common/CompilerConfiguration.java:1564 (getInfo flex2/compiler/common/CompilerConfiguration.java:1577)
    (
        "compiler.show-actionscript-warnings",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/CompilerConfiguration.java:1598
    ("compiler.show-binding-warnings", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/CompilerConfiguration.java:1617
    ("compiler.show-dependency-warnings", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/CompilerConfiguration.java:1633 (getInfo flex2/compiler/common/CompilerConfiguration.java:1638)
    (
        "compiler.show-deprecation-warnings",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/CompilerConfiguration.java:1739 (getInfo flex2/compiler/common/CompilerConfiguration.java:1744)
    (
        "compiler.show-invalid-css-property-warnings",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/CompilerConfiguration.java:1715
    (
        "compiler.show-shadowed-device-font-warnings",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/CompilerConfiguration.java:1775
    (
        "compiler.show-unused-type-selector-warnings",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/CompilerConfiguration.java:1796
    (
        "compiler.signature-directory",
        1,
        &["relative-directory"],
        &["Str"],
    ), // flex2/compiler/common/CompilerConfiguration.java:1852 (getInfo flex2/compiler/common/CompilerConfiguration.java:1900)
    ("compiler.source-path", -1, &["path-element"], &["Str"]), // flex2/compiler/common/CompilerConfiguration.java:1983 (getInfo flex2/compiler/common/CompilerConfiguration.java:2025)
    ("compiler.strict", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/CompilerConfiguration.java:2060
    ("compiler.theme", -1, &["filename"], &["Str"]), // flex2/compiler/common/CompilerConfiguration.java:2118 (getInfo flex2/compiler/common/CompilerConfiguration.java:2139)
    ("compiler.translation-format", 1, &["Str"], &["Str"]), // flex2/compiler/common/CompilerConfiguration.java:2282 (getInfo flex2/compiler/common/CompilerConfiguration.java:2287)
    (
        "compiler.use-resource-bundle-metadata",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/CompilerConfiguration.java:2309
    ("compiler.verbose-stacktraces", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/CompilerConfiguration.java:2335
    (
        "compiler.warn-array-tostring-changes",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/CompilerConfiguration.java:2351 (getInfo flex2/compiler/common/CompilerConfiguration.java:2356)
    (
        "compiler.warn-assignment-within-conditional",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/CompilerConfiguration.java:2372 (getInfo flex2/compiler/common/CompilerConfiguration.java:2377)
    ("compiler.warn-bad-array-cast", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/CompilerConfiguration.java:2393 (getInfo flex2/compiler/common/CompilerConfiguration.java:2398)
    ("compiler.warn-bad-bool-assignment", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/CompilerConfiguration.java:2414 (getInfo flex2/compiler/common/CompilerConfiguration.java:2419)
    ("compiler.warn-bad-date-cast", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/CompilerConfiguration.java:2435 (getInfo flex2/compiler/common/CompilerConfiguration.java:2440)
    ("compiler.warn-bad-es3-type-method", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/CompilerConfiguration.java:2456 (getInfo flex2/compiler/common/CompilerConfiguration.java:2461)
    ("compiler.warn-bad-es3-type-prop", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/CompilerConfiguration.java:2477 (getInfo flex2/compiler/common/CompilerConfiguration.java:2482)
    ("compiler.warn-bad-nan-comparison", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/CompilerConfiguration.java:2498 (getInfo flex2/compiler/common/CompilerConfiguration.java:2503)
    ("compiler.warn-bad-null-assignment", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/CompilerConfiguration.java:2519 (getInfo flex2/compiler/common/CompilerConfiguration.java:2524)
    ("compiler.warn-bad-null-comparison", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/CompilerConfiguration.java:2540 (getInfo flex2/compiler/common/CompilerConfiguration.java:2545)
    (
        "compiler.warn-bad-undefined-comparison",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/CompilerConfiguration.java:2561 (getInfo flex2/compiler/common/CompilerConfiguration.java:2566)
    (
        "compiler.warn-boolean-constructor-with-no-args",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/CompilerConfiguration.java:2582 (getInfo flex2/compiler/common/CompilerConfiguration.java:2587)
    ("compiler.warn-changes-in-resolve", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/CompilerConfiguration.java:2603 (getInfo flex2/compiler/common/CompilerConfiguration.java:2608)
    ("compiler.warn-class-is-sealed", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/CompilerConfiguration.java:2624 (getInfo flex2/compiler/common/CompilerConfiguration.java:2629)
    (
        "compiler.warn-const-not-initialized",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/CompilerConfiguration.java:2645 (getInfo flex2/compiler/common/CompilerConfiguration.java:2650)
    (
        "compiler.warn-constructor-returns-value",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/CompilerConfiguration.java:2666 (getInfo flex2/compiler/common/CompilerConfiguration.java:2671)
    (
        "compiler.warn-deprecated-event-handler-error",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/CompilerConfiguration.java:2687 (getInfo flex2/compiler/common/CompilerConfiguration.java:2692)
    (
        "compiler.warn-deprecated-function-error",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/CompilerConfiguration.java:2708 (getInfo flex2/compiler/common/CompilerConfiguration.java:2713)
    (
        "compiler.warn-deprecated-property-error",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/CompilerConfiguration.java:2729 (getInfo flex2/compiler/common/CompilerConfiguration.java:2734)
    (
        "compiler.warn-duplicate-argument-names",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/CompilerConfiguration.java:2750 (getInfo flex2/compiler/common/CompilerConfiguration.java:2755)
    (
        "compiler.warn-duplicate-variable-def",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/CompilerConfiguration.java:2771 (getInfo flex2/compiler/common/CompilerConfiguration.java:2776)
    ("compiler.warn-for-var-in-changes", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/CompilerConfiguration.java:2792 (getInfo flex2/compiler/common/CompilerConfiguration.java:2797)
    ("compiler.warn-import-hides-class", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/CompilerConfiguration.java:2813 (getInfo flex2/compiler/common/CompilerConfiguration.java:2818)
    ("compiler.warn-instance-of-changes", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/CompilerConfiguration.java:2834 (getInfo flex2/compiler/common/CompilerConfiguration.java:2839)
    ("compiler.warn-internal-error", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/CompilerConfiguration.java:2855 (getInfo flex2/compiler/common/CompilerConfiguration.java:2860)
    ("compiler.warn-level-not-supported", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/CompilerConfiguration.java:2876 (getInfo flex2/compiler/common/CompilerConfiguration.java:2881)
    (
        "compiler.warn-missing-namespace-decl",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/CompilerConfiguration.java:2897 (getInfo flex2/compiler/common/CompilerConfiguration.java:2902)
    (
        "compiler.warn-negative-uint-literal",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/CompilerConfiguration.java:2918 (getInfo flex2/compiler/common/CompilerConfiguration.java:2923)
    ("compiler.warn-no-constructor", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/CompilerConfiguration.java:2939 (getInfo flex2/compiler/common/CompilerConfiguration.java:2944)
    (
        "compiler.warn-no-explicit-super-call-in-constructor",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/CompilerConfiguration.java:2960 (getInfo flex2/compiler/common/CompilerConfiguration.java:2965)
    ("compiler.warn-no-type-decl", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/CompilerConfiguration.java:2981 (getInfo flex2/compiler/common/CompilerConfiguration.java:2986)
    (
        "compiler.warn-number-from-string-changes",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/CompilerConfiguration.java:3002 (getInfo flex2/compiler/common/CompilerConfiguration.java:3007)
    (
        "compiler.warn-scoping-change-in-this",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/CompilerConfiguration.java:3023 (getInfo flex2/compiler/common/CompilerConfiguration.java:3028)
    (
        "compiler.warn-slow-text-field-addition",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/CompilerConfiguration.java:3044 (getInfo flex2/compiler/common/CompilerConfiguration.java:3049)
    (
        "compiler.warn-unlikely-function-value",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/CompilerConfiguration.java:3065 (getInfo flex2/compiler/common/CompilerConfiguration.java:3070)
    (
        "compiler.warn-xml-class-has-changed",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/CompilerConfiguration.java:3086 (getInfo flex2/compiler/common/CompilerConfiguration.java:3091)
    ("debug-password", 1, &["Str"], &["Str"]), // flex2/compiler/common/Configuration.java:525 (getInfo flex2/compiler/common/Configuration.java:530)
    ("default-background-color", 1, &["Int"], &["Int"]), // flex2/compiler/common/Configuration.java:551 (getInfo flex2/compiler/common/Configuration.java:556)
    ("default-frame-rate", 1, &["Int"], &["Int"]), // flex2/compiler/common/Configuration.java:577 (getInfo flex2/compiler/common/Configuration.java:586)
    (
        "default-script-limits",
        2,
        &["max-recursion-depth", "max-execution-time"],
        &["Int", "Int"],
    ), // flex2/compiler/common/Configuration.java:626 (getInfo flex2/compiler/common/Configuration.java:641)
    ("default-size", 2, &["width", "height"], &["Int", "Int"]), // flex2/compiler/common/Configuration.java:670 (getInfo flex2/compiler/common/Configuration.java:682)
    ("dump-config", 1, &["filename"], &["Str"]), // flex2/tools/ToolsConfiguration.java:332 (getInfo flex2/tools/ToolsConfiguration.java:338)
    ("externs", -1, &["symbol"], &["Str"]), // flex2/compiler/common/Configuration.java:724 (getInfo flex2/compiler/common/Configuration.java:729)
    ("file-specs", -1, &["path-element"], &["Str"]), // flex2/tools/CommandLineConfiguration.java:138 (getInfo flex2/tools/CommandLineConfiguration.java:143)
    ("frames.frame", -1, &["label", "classname"], &["Str"]), // flex2/compiler/common/FramesConfiguration.java:69 (getInfo flex2/compiler/common/FramesConfiguration.java:92)
    ("framework", 1, &["Str"], &["Str"]), // flex2/compiler/common/Configuration.java:358
    ("generate-frame-loader", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/Configuration.java:793 (getInfo flex2/compiler/common/Configuration.java:798)
    ("generated-output", 1, &["directory"], &["Str"]), // flex2/compiler/common/Configuration.java:822 (getInfo flex2/compiler/common/Configuration.java:828)
    ("help", -1, &["keyword"], &["Str"]), // flex2/tools/CommandLineConfiguration.java:164 (getInfo flex2/tools/CommandLineConfiguration.java:168)
    (
        "include-inheritance-dependencies-only",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/Configuration.java:1660 (getInfo flex2/compiler/common/Configuration.java:1666)
    ("include-resource-bundles", -1, &["bundle"], &["Str"]), // flex2/tools/CommandLineConfiguration.java:195 (getInfo flex2/tools/CommandLineConfiguration.java:200)
    ("includes", -1, &["symbol"], &["Str"]), // flex2/compiler/common/Configuration.java:862 (getInfo flex2/compiler/common/Configuration.java:867)
    ("lazy-init", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/Configuration.java:894 (getInfo flex2/compiler/common/Configuration.java:899)
    (
        "licenses.license",
        2,
        &["product", "serial-number"],
        &["Str", "Str"],
    ), // flex2/tools/LicensesConfiguration.java:51 (getInfo flex2/tools/LicensesConfiguration.java:62)
    ("link-report", 1, &["filename"], &["Str"]), // flex2/compiler/common/Configuration.java:926 (getInfo flex2/compiler/common/Configuration.java:931)
    ("load-config", 1, &["filename"], &["Str"]), // flex2/tools/CommandLineConfiguration.java:223 (getInfo flex2/tools/CommandLineConfiguration.java:231)
    ("load-externs", 1, &["filename"], &["Str"]), // flex2/compiler/common/Configuration.java:978 (getInfo flex2/compiler/common/Configuration.java:1007)
    ("metadata.contributor", 1, &["name"], &["Str"]), // flex2/compiler/common/MetadataConfiguration.java:135 (getInfo flex2/compiler/common/MetadataConfiguration.java:140)
    ("metadata.creator", 1, &["name"], &["Str"]), // flex2/compiler/common/MetadataConfiguration.java:162 (getInfo flex2/compiler/common/MetadataConfiguration.java:167)
    ("metadata.date", 1, &["text"], &["Str"]), // flex2/compiler/common/MetadataConfiguration.java:189 (getInfo flex2/compiler/common/MetadataConfiguration.java:194)
    ("metadata.description", 1, &["text"], &["Str"]), // flex2/compiler/common/MetadataConfiguration.java:211 (getInfo flex2/compiler/common/MetadataConfiguration.java:216)
    ("metadata.language", 1, &["code"], &["Str"]), // flex2/compiler/common/MetadataConfiguration.java:233 (getInfo flex2/compiler/common/MetadataConfiguration.java:238)
    (
        "metadata.localized-description",
        2,
        &["text", "lang"],
        &["Str", "Str"],
    ), // flex2/compiler/common/MetadataConfiguration.java:258 (getInfo flex2/compiler/common/MetadataConfiguration.java:263)
    (
        "metadata.localized-title",
        2,
        &["title", "lang"],
        &["Str", "Str"],
    ), // flex2/compiler/common/MetadataConfiguration.java:283 (getInfo flex2/compiler/common/MetadataConfiguration.java:288)
    ("metadata.publisher", 1, &["name"], &["Str"]), // flex2/compiler/common/MetadataConfiguration.java:310 (getInfo flex2/compiler/common/MetadataConfiguration.java:315)
    ("metadata.title", 1, &["text"], &["Str"]), // flex2/compiler/common/MetadataConfiguration.java:336 (getInfo flex2/compiler/common/MetadataConfiguration.java:341)
    ("output", 1, &["filename"], &["Str"]), // flex2/tools/CommandLineConfiguration.java:246 (getInfo flex2/tools/CommandLineConfiguration.java:251)
    ("projector", 1, &["Str"], &["Str"]), // flex2/tools/CommandLineConfiguration.java:273 (getInfo flex2/tools/CommandLineConfiguration.java:278)
    ("raw-metadata", 1, &["text"], &["Str"]), // flex2/compiler/common/Configuration.java:1069 (getInfo flex2/compiler/common/Configuration.java:1080)
    ("remove-unused-rsls", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/Configuration.java:1629 (getInfo flex2/compiler/common/Configuration.java:1635)
    ("resource-bundle-list", 1, &["filename"], &["Str"]), // flex2/compiler/common/Configuration.java:1107 (getInfo flex2/compiler/common/Configuration.java:1112)
    ("runtime-shared-libraries", -1, &["url"], &["Str"]), // flex2/compiler/common/Configuration.java:1134 (getInfo flex2/compiler/common/Configuration.java:1143)
    (
        "runtime-shared-library-path",
        -1,
        &[
            "path-element",
            "rsl-url",
            "policy-file-url",
            "rsl-url",
            "policy-file-url",
            "rsl-url",
            "policy-file-url",
            "rsl-url",
            "policy-file-url",
            "rsl-url",
            "policy-file-url",
        ],
        &["Str"],
    ), // flex2/compiler/common/Configuration.java:1416 (getInfo flex2/compiler/common/Configuration.java:1486)
    (
        "runtime-shared-library-settings.application-domain",
        -1,
        &["path-element", "application-domain-target"],
        &["Str"],
    ), // flex2/compiler/common/RuntimeSharedLibrarySettingsConfiguration.java:224 (getInfo flex2/compiler/common/RuntimeSharedLibrarySettingsConfiguration.java:269)
    (
        "runtime-shared-library-settings.force-rsls",
        -1,
        &["path-element"],
        &["Str"],
    ), // flex2/compiler/common/RuntimeSharedLibrarySettingsConfiguration.java:98 (getInfo flex2/compiler/common/RuntimeSharedLibrarySettingsConfiguration.java:130)
    ("size-report", 1, &["filename"], &["Str"]), // flex2/compiler/common/Configuration.java:958 (getInfo flex2/compiler/common/Configuration.java:963)
    (
        "static-link-runtime-shared-libraries",
        1,
        &["Bool"],
        &["Bool"],
    ), // flex2/compiler/common/Configuration.java:1570
    ("swc-checksum", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/Configuration.java:1915 (getInfo flex2/compiler/common/Configuration.java:1920)
    ("swf-version", 1, &["Int"], &["Int"]),    // flex2/compiler/common/Configuration.java:1843
    ("target-player", 1, &["version"], &["Str"]), // flex2/compiler/common/Configuration.java:1759 (getInfo flex2/compiler/common/Configuration.java:1820)
    ("tools-locale", 1, &["Str"], &["Str"]),      // flex2/compiler/common/Configuration.java:2010
    ("use-direct-blit", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/Configuration.java:1869
    ("use-gpu", 1, &["Bool"], &["Bool"]),         // flex2/compiler/common/Configuration.java:1890
    ("use-network", 1, &["Bool"], &["Bool"]),     // flex2/compiler/common/Configuration.java:1165
    ("verify-digests", 1, &["Bool"], &["Bool"]), // flex2/compiler/common/Configuration.java:1598 (getInfo flex2/compiler/common/Configuration.java:1604)
    ("version", 1, &["Bool"], &["Bool"]),        // flex2/tools/CommandLineConfiguration.java:294
    ("warnings", 1, &["Bool"], &["Bool"]), // flex2/tools/ToolsConfiguration.java:311 (getInfo flex2/tools/ToolsConfiguration.java:316)
];

pub(crate) const CHILD_CONFIGS: &[(&str, &str)] = &[
    ("compiler", "flex2/compiler/common/Configuration.java:468"),
    (
        "compiler.extensions",
        "flex2/compiler/common/CompilerConfiguration.java:3166",
    ),
    (
        "compiler.fonts",
        "flex2/compiler/common/CompilerConfiguration.java:854",
    ),
    (
        "compiler.fonts.languages",
        "flex2/compiler/common/FontsConfiguration.java:141",
    ),
    (
        "compiler.mxml",
        "flex2/compiler/common/CompilerConfiguration.java:1385",
    ),
    (
        "compiler.namespaces",
        "flex2/compiler/common/CompilerConfiguration.java:1438",
    ),
    ("frames", "flex2/compiler/common/Configuration.java:777"),
    ("licenses", "flex2/compiler/common/Configuration.java:1041"),
    ("metadata", "flex2/compiler/common/Configuration.java:1029"),
    (
        "runtime-shared-library-settings",
        "flex2/compiler/common/Configuration.java:1053",
    ),
];
