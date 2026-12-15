import flex2.compiler.util.ThreadLocalToolkit;
import flash.localization.LocalizationManager;
import flex2.tools.Tool;
import flex2.tools.VersionInfo;

/** Residual tool/version utility paths. */
public class ToolProbe {
    interface Op { void run() throws Exception; }
    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName()); }
    }

    public static void main(String[] args) throws Exception {
        ThreadLocalToolkit.setLocalizationManager(new LocalizationManager());
        final String license = args.length > 0 ? args[0] : "license.properties";

        call("tool-license-valid", () -> {
            System.out.println("entries=" + Tool.getLicenseMapFromFile(license).size());
        });

        call("tool-license-missing", () -> {
            Tool.getLicenseMapFromFile("no-such-license.properties");
        });

        call("versioninfo-build", () -> {
            VersionInfo.buildMessage();
            VersionInfo.getBuild();
            VersionInfo.getFlexVersion();
            VersionInfo.getLibVersion();
        });

        call("versioninfo-compare", () -> {
            String[] v = {"1.0", "1.1", "1.2", "1.10", "2.0", "0.9", "garbage", ""};
            for (String a : v) {
                for (String b : v) {
                    VersionInfo.compareVersions(a, b, false);
                    VersionInfo.compareVersions(a, b, true);
                }
            }
            VersionInfo.compareVersions("1.2", "1.2", false);
        });

        call("versioninfo-isnewer", () -> {
            VersionInfo.IsNewerLibVersion("2.0", false);
            VersionInfo.IsNewerLibVersion("1.0", false);
            VersionInfo.IsNewerLibVersion("1.3", true);
            VersionInfo.IsNewerLibVersion("bad", false);
        });

        System.out.println("tool probe done");
    }
}
