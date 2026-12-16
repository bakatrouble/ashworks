import flex2.compiler.config.CommandLineConfigurator;
import flex2.compiler.config.ConfigurationBuffer;
import flex2.compiler.config.ConfigurationInfo;
import flex2.compiler.config.ConfigurationValue;
import flex2.compiler.config.FileConfigurator;
import flex2.compiler.config.SystemPropertyConfigurator;
import flash.localization.LocalizationManager;
import java.io.ByteArrayInputStream;
import java.io.File;
import java.io.InputStream;
import java.io.StringReader;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.Arrays;
import java.util.HashSet;
import java.util.Set;

/** Direct driver for residual file/system/command-line configurator paths. */
public class ConfigProbe {
    interface Op { void run() throws Exception; }
    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) {
            Throwable c = t;
            while (c.getCause() != null) c = c.getCause();
            System.out.println("skip " + name + " " + t.getClass().getSimpleName() + ": " + c);
        }
    }

    static ConfigurationBuffer buf() {
        return new ConfigurationBuffer(flex2.compiler.common.CompilerConfiguration.class);
    }

    public static class ValueObj {
        public String name;
        public int count;
    }

    public static void cfgValue(ConfigurationValue cv, ValueObj v) {}

    static java.util.List<String> names(ConfigurationBuffer b) {
        java.util.List<String> out = new java.util.ArrayList<String>();
        java.util.Iterator<String> it = b.getVarIterator();
        while (it.hasNext()) out.add(it.next());
        return out;
    }

    static void loadStr(String name, String xml, boolean ignore) {
        call(name, () -> {
            ConfigurationBuffer b = buf();
            InputStream in = new ByteArrayInputStream(xml.getBytes(StandardCharsets.UTF_8));
            FileConfigurator.load(b, in, name + ".xml", null, "flex-config", ignore);
            System.out.println("loaded " + name + " vars=" + names(b).size());
        });
    }

    public static void main(String[] args) throws Exception {
        LocalizationManager lm = new LocalizationManager();
        flex2.compiler.util.ThreadLocalToolkit.setLocalizationManager(lm);

        // Reader overload + normal vars, append flag, nested value elements.
        call("FileConfigurator-reader", () -> {
            ConfigurationBuffer b = buf();
            String xml = "<flex-config><debug>true</debug>"
                + "<source-path append=\"true\"><path-element>a</path-element><path-element>b</path-element></source-path>"
                + "<define append=\"false\"><name>CFG::X</name><value>true</value></define>"
                + "</flex-config>";
            FileConfigurator.load(b, new StringReader(xml), "reader.xml", "flex-config");
            System.out.println("reader vars=" + names(b));
        });

        // Wrong root element -> IncorrectElement.
        loadStr("FileConfigurator-bad-root", "<wrong-config><debug>true</debug></wrong-config>", false);

        // Unknown variable -> UnknownVariable (or ignore branch when ignoreUnknownItems=true).
        loadStr("FileConfigurator-unknown", "<flex-config><no-such-var>x</no-such-var></flex-config>", false);
        loadStr("FileConfigurator-unknown-ignore",
            "<flex-config><no-such-var><nested>x</nested></no-such-var><debug>true</debug></flex-config>", true);

        // Unexpected CDATA / bad append values.
        loadStr("FileConfigurator-bad-append",
            "<flex-config><source-path append=\"maybe\"><path-element>a</path-element></source-path></flex-config>", false);
        loadStr("FileConfigurator-cdata", "<flex-config><debug>junk<inner>x</inner></debug></flex-config>", false);

        // Child config with file-path: child config class for "fonts" is FontsConfiguration.
        call("FileConfigurator-child", () -> {
            File child = new File("fc-child.xml").getAbsoluteFile();
            Files.write(child.toPath(), ("<fonts><local-fonts-snapshot>fonts.snapshot</local-fonts-snapshot>"
                + "<max-cached-fonts>64</max-cached-fonts></fonts>").getBytes(StandardCharsets.UTF_8));
            String xml = "<flex-config><fonts file-path=\"" + child.getName() + "\"/></flex-config>";
            ConfigurationBuffer b = buf();
            InputStream in = new ByteArrayInputStream(xml.getBytes(StandardCharsets.UTF_8));
            FileConfigurator.load(b, in, "fc-parent.xml", child.getParent(), "flex-config", false);
            System.out.println("child vars=" + names(b));
        });

        // String-path overload: success and FileNotFound.
        call("FileConfigurator-path", () -> {
            File f = new File("fc-path.xml").getAbsoluteFile();
            Files.write(f.toPath(), "<flex-config><debug>true</debug></flex-config>".getBytes(StandardCharsets.UTF_8));
            ConfigurationBuffer b = buf();
            FileConfigurator.load(b, f.getAbsolutePath(), "flex-config");
            System.out.println("path vars=" + names(b).size());
        });
        call("FileConfigurator-path-missing", () -> {
            ConfigurationBuffer b = buf();
            FileConfigurator.load(b, "does-not-exist-fc.xml", null, -1, "flex-config");
        });
        call("FileConfigurator-path-context", () -> {
            File f = new File("fc-context.xml").getAbsoluteFile();
            Files.write(f.toPath(), "<flex-config><debug>true</debug></flex-config>".getBytes(StandardCharsets.UTF_8));
            ConfigurationBuffer b = buf();
            FileConfigurator.load(b, f.getName(), f.getParent(), 3, "flex-config");
            System.out.println("context vars=" + names(b).size());
        });

        // formatBuffer.
        call("FileConfigurator-format", () -> {
            ConfigurationBuffer b = buf();
            b.setVar("debug", "true", "probe", -1);
            String out = FileConfigurator.formatBuffer(b, "flex-config", lm, "flex");
            System.out.println("formatted " + out.length());
        });

        // SystemPropertyConfigurator: matching prefix with valid var + non-matching prop token.
        call("SystemPropertyConfigurator", () -> {
            System.setProperty("flexconf.debug", "true");
            System.setProperty("flexconf.source-path", "a,b");
            System.setProperty("flexconf.no-such-var", "x");
            System.setProperty("flexconf.unrelated", "abc");
            ConfigurationBuffer b = buf();
            SystemPropertyConfigurator.load(b, "flexconf");
            System.out.println("sysprops vars=" + names(b).size());
        });
        call("SystemPropertyConfigurator-null-prefix", () -> {
            ConfigurationBuffer b = buf();
            SystemPropertyConfigurator.load(b, null);
            System.out.println("null-prefix vars=" + names(b).size());
        });

        // ConfigurationInfo.setSetterMethod (protected -> reflection) and deprecated info.
        call("ConfigurationInfo", () -> {
            ConfigurationInfo ci = new ConfigurationInfo(1, "value");
            Method setter = flex2.compiler.common.FontsConfiguration.class.getMethod(
                "cfgMaxCachedFonts", flex2.compiler.config.ConfigurationValue.class, String.class);
            Method sm = ConfigurationInfo.class.getDeclaredMethod("setSetterMethod", Method.class);
            sm.setAccessible(true);
            sm.invoke(ci, setter);
            System.out.println("args=" + ci.getArgCount() + " replacement=" + ci.getDeprecatedReplacement()
                + " since=" + ci.getDeprecatedSince());

            ConfigurationInfo vo = new ConfigurationInfo();
            Method voSetter = ConfigProbe.class.getDeclaredMethod("cfgValue", ConfigurationValue.class, ValueObj.class);
            sm.invoke(vo, voSetter);
            System.out.println("value-object args=" + vo.getArgCount() + " type=" + vo.getArgType(0));
        });

        // CommandLineConfigurator parse / brief / usage / syntax description.
        call("CommandLineConfigurator-parse", () -> {
            ConfigurationBuffer b = new ConfigurationBuffer(flex2.tools.CommandLineConfiguration.class);
            CommandLineConfigurator.parse(b, null, new String[]{
                "-debug=true", "-source-path+=a", "Default.as"});
            System.out.println("cli vars=" + names(b).size());
        });
        call("CommandLineConfigurator-define", () -> {
            ConfigurationBuffer b = buf();
            CommandLineConfigurator.parse(b, null, new String[]{"-define=CFG::Y,false"});
            System.out.println("define vars=" + names(b).size());
        });
        call("CommandLineConfigurator-help", () -> {
            ConfigurationBuffer b = buf();
            Set<String> kw = new HashSet<String>(Arrays.asList("debug", "source-path"));
            System.out.println("brief=" + CommandLineConfigurator.brief("mxmlc", "file", lm, "flex"));
            System.out.println("usage=" + CommandLineConfigurator.usage("mxmlc", "file", b, kw, lm, "flex").length());
            System.out.println("syntax=" + CommandLineConfigurator.getSyntaxDescription("mxmlc", "file", false, lm, "flex"));
            System.out.println("syntax-adv=" + CommandLineConfigurator.getSyntaxDescription("mxmlc", "file", true, lm, "flex"));
        });
    }
}
