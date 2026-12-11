//! The `_<Main>WatcherSetupUtil` class (`WatcherSetupUtil.vm` port).

use std::fmt::Write as _;
/// Inputs to [`emit_watcher_setup_util`].
#[derive(Debug, Clone)]
pub struct WatcherData {
    pub class_name: String,
    pub main_class: String,
}

/// The `_<Main>WatcherSetupUtil` class (structural port of
/// `WatcherSetupUtil.vm` output: static `init` binding the util onto the
/// document class, plus the `IWatcherSetupUtil2.setup` skeleton; the
/// per-binding watcher graph is future work owned with the databinding
/// pass).
#[must_use]
pub fn emit_watcher_setup_util(data: &WatcherData) -> String {
    let mut out = String::new();
    out.push_str("package\n{\n");
    out.push_str("import mx.core.IFlexModuleFactory;\n");
    out.push_str("import mx.binding.IWatcherSetupUtil2;\n");
    out.push_str("import mx.binding.Watcher;\n");
    out.push_str("\n[ExcludeClass]\n");
    let _ = writeln!(out, "public class {}", data.class_name);
    out.push_str("    implements mx.binding.IWatcherSetupUtil2\n");
    out.push_str("{\n");
    let _ = writeln!(out, "    public function {}()", data.class_name);
    out.push_str("    {\n");
    out.push_str("        super();\n");
    out.push_str("    }\n\n");
    out.push_str("    public static function init(fbs:IFlexModuleFactory):void\n");
    out.push_str("    {\n");
    let _ = writeln!(out, "        import {};", data.main_class);
    let _ = write!(
        out,
        "        ({}).watcherSetupUtil = new {}();",
        data.main_class, data.class_name
    );
    out.push_str("    }\n\n");
    out.push_str("    public function setup(target:Object,\n");
    out.push_str("                          propertyGetter:Function,\n");
    out.push_str("                          staticPropertyGetter:Function,\n");
    out.push_str("                          bindings:Array,\n");
    out.push_str("                          watchers:Array):void\n");
    out.push_str("    {\n");
    out.push_str("        import mx.binding.PropertyWatcher;\n");
    out.push_str("        if (target == null || watchers == null) {\n");
    out.push_str("            return;\n");
    out.push_str("        }\n");
    out.push_str("        var watcher:PropertyWatcher = new PropertyWatcher(\"\", null);\n");
    out.push_str("        watchers.push(watcher);\n");
    out.push_str("        if (bindings == null || propertyGetter == null) {\n");
    out.push_str("            return;\n");
    out.push_str("        }\n");
    out.push_str("    }\n");
    out.push_str("}\n\n}\n");
    out
}
