import flex2.compiler.config.ConfigurationBuffer;
import flex2.compiler.config.ConfigurationValue;
import flex2.tools.CommandLineConfiguration;
import flex2.tools.LicensesConfiguration;
import flex2.tools.ToolsConfiguration;
import flex2.compiler.common.CompilerConfiguration;
import flex2.compiler.common.Configuration;
import flex2.compiler.util.ConsoleLogger;
import flex2.compiler.util.ThreadLocalToolkit;
import java.io.File;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.Collections;
import java.util.HashMap;
import java.util.Map;

public class CompresToolsProbe {

    interface Op { void run() throws Exception; }
    static void call(String name, Op op) {
        try { op.run(); System.out.println("ok " + name); }
        catch (Throwable t) { System.out.println("skip " + name + " " + t.getClass().getSimpleName()); }
    }

    static Object invoke(Object target, Class<?> cls, String name, Class<?>[] types, Object... args) throws Exception {
        Method m = cls.getDeclaredMethod(name, types);
        m.setAccessible(true);
        return m.invoke(target, args);
    }
    static void setField(Object target, String name, Object value) throws Exception {
        Class<?> c = target.getClass();
        while (c != null) {
            try { Field f = c.getDeclaredField(name); f.setAccessible(true); f.set(target, value); return; }
            catch (NoSuchFieldException e) { c = c.getSuperclass(); }
        }
        throw new NoSuchFieldException(name);
    }
    public static void main(String[] args) {
        ThreadLocalToolkit.setLogger(new ConsoleLogger());
        call("licenses-map", () -> {
            LicensesConfiguration lc = new LicensesConfiguration();
            Map<String, String> map = new HashMap<>();
            map.put("product", "serial");
            lc.setLicenseMap(map);
            System.out.println("map=" + lc.getLicenseMap());
        });
        call("cmdline-accessors", () -> {
            CommandLineConfiguration c = new CommandLineConfiguration();
            c.cfgHelp(null, new String[]{"help"});
            c.cfgVersion(null, true);
            System.out.println("files=" + c.getFileSpecs());
            System.out.println("allowMultiple=" + CommandLineConfiguration.getFileSpecsInfo().allowMultiple());
            System.out.println("checkFS=" + invoke(c, CommandLineConfiguration.class,
                "checkTargetFileInFileSystem", new Class<?>[0]));
        });
        call("cmdline-validate-missing-target", () -> {
            CommandLineConfiguration c = new CommandLineConfiguration();
            ConfigurationBuffer buf = new ConfigurationBuffer(CommandLineConfiguration.class);
            try { c.validate(buf); System.out.println("validate ok"); }
            catch (Throwable t) { System.out.println("validate " + t.getClass().getSimpleName()); }
        });
        call("cmdline-validate-ioerror", () -> {
            CommandLineConfiguration c = new CommandLineConfiguration();
            setField(c, "fileSpecs", new java.util.ArrayList<String>(
                Collections.singletonList(new File("no-such-target-file.as").getAbsolutePath())));
            ConfigurationBuffer buf = new ConfigurationBuffer(CommandLineConfiguration.class);
            try { c.validate(buf); System.out.println("validate ok"); }
            catch (Throwable t) { System.out.println("validate " + t.getClass().getSimpleName()); }
        });
        call("output-directory", () -> {
            CommandLineConfiguration c = new CommandLineConfiguration();
            setField(c, "output", new File("out/compres.swf").getPath());
            System.out.println("dir=" + invoke(c, ToolsConfiguration.class,
                "createOutputDirectory",
                new Class<?>[]{ConfigurationBuffer.class, String.class},
                new ConfigurationBuffer(CommandLineConfiguration.class), "generated"));
        });
        call("generated-dirs", () -> {
            CommandLineConfiguration c = new CommandLineConfiguration();
            setField(c, "fileSpecs", new java.util.ArrayList<String>(
                Collections.singletonList(new File("compres.as").getAbsolutePath())));
            CompilerConfiguration cc = new CompilerConfiguration(new Configuration());
            cc.setKeepGeneratedActionScript(true);
            cc.setGeneratedDirectory("rel-generated");
            cc.setKeepGeneratedSignatures(true);
            cc.setSignatureDirectory("rel-signatures");
            ConfigurationBuffer buf = new ConfigurationBuffer(CommandLineConfiguration.class);
            invoke(c, ToolsConfiguration.class, "validateKeepGeneratedActionScript",
                new Class<?>[]{ConfigurationBuffer.class, CompilerConfiguration.class}, buf, cc);
            invoke(c, ToolsConfiguration.class, "validateKeepGeneratedSignatures",
                new Class<?>[]{ConfigurationBuffer.class, CompilerConfiguration.class}, buf, cc);
            System.out.println("gen=" + cc.getGeneratedDirectory() + " sig=" + cc.getSignatureDirectory());
        });
        call("deprecated-options", () -> {
            CommandLineConfiguration c = new CommandLineConfiguration();
            ConfigurationBuffer buf = new ConfigurationBuffer(CommandLineConfiguration.class);
            buf.setVar("compiler.verbose-stacktraces", "true", "command-line", 0);
            invoke(c, ToolsConfiguration.class, "processDeprecatedOptions",
                new Class<?>[]{ConfigurationBuffer.class}, buf);
            System.out.println("warnings=" + ThreadLocalToolkit.warningCount());
        });
        call("dump-config", () -> {
            CommandLineConfiguration c = new CommandLineConfiguration();
            setField(c, "dumpConfigFile", "dumped.xml");
            System.out.println("dump=" + c.getDumpConfig());
        });
    }
}
