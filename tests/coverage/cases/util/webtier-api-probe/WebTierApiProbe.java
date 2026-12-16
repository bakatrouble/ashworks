import flash.localization.LocalizationManager;
import flex2.compiler.common.Configuration;
import flex2.compiler.io.LocalFile;
import flex2.compiler.io.TextFile;
import flex2.compiler.swc.SwcCache;
import flex2.compiler.util.ConsoleLogger;
import flex2.compiler.util.NameMappings;
import flex2.compiler.util.ThreadLocalToolkit;
import flex2.tools.WebTierAPI;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.nio.file.Files;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/** Drive WebTierAPI mime helpers, SWF optimization and the webtier compile entry point. */
public class WebTierApiProbe {
    public static void main(String[] args) throws Exception {
        ThreadLocalToolkit.setLocalizationManager(new LocalizationManager());
        ThreadLocalToolkit.setLogger(new ConsoleLogger());

        System.out.println(Arrays.toString(WebTierAPI.getFileSpecMimeTypes()));
        System.out.println(Arrays.toString(WebTierAPI.getSourceListMimeTypes()));
        System.out.println(Arrays.toString(WebTierAPI.getSourcePathMimeTypes()));
        System.out.println(Arrays.toString(WebTierAPI.getTargetMimeTypes()));

        for (String swf : args) {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            System.out.println(WebTierAPI.optimize(new FileInputStream(swf), out));
            out.reset();
            System.out.println(WebTierAPI.optimize(new FileInputStream(swf), out, new Configuration()));
        }

        Configuration cfg = new Configuration();
        cfg.getCompilerConfiguration().cfgTranslationFormat(null,
            "flex2.compiler.i18n.PropertyTranslationFormat");
        flex2.compiler.Transcoder[] transcoders = WebTierAPI.getTranscoders(cfg);
        flex2.compiler.SubCompiler[] compilers = WebTierAPI.getCompilers(
            cfg.getCompilerConfiguration(), new NameMappings(), transcoders);
        System.out.println(transcoders.length + compilers.length);

        File target = new File("probeTarget.as");
        Files.write(target.toPath(), "package { public class probeTarget {} }".getBytes("UTF8"));
        WebTierAPI.checkSupportedTargetMimeType(new LocalFile(target));
        try {
            WebTierAPI.checkSupportedTargetMimeType(
                new TextFile("x", "bad.txt", ".", "bad/mime"));
        } catch (Exception e) {
            System.out.println("bad mime: " + e.getClass().getName());
        }
        Map<String, List<String>> licenseMap = new HashMap<String, List<String>>();
        try {
            System.out.println(WebTierAPI.compile(new LocalFile(target), cfg,
                new SwcCache(), licenseMap));
        } catch (Throwable t) {
            System.out.println("compile: " + t.getClass().getName());
        }
    }
}
