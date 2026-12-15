import flash.localization.LocalizationManager;
import flex2.compiler.io.LocalFile;
import flex2.compiler.io.VirtualFile;
import flex2.compiler.util.ConsoleLogger;
import flex2.compiler.util.ManifestParser;
import flex2.compiler.util.NameMappings;
import flex2.compiler.util.ThreadLocalToolkit;

import java.io.ByteArrayInputStream;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;

/** Drive ManifestParser.parse and its SAX handler's success/error arms. */
public class ManifestParserProbe {
    static final String NS = "http://ns.adobe.com/mxml/2009";

    static class IoFile implements VirtualFile {
        public String getName() { return "io-manifest.xml"; }
        public String getNameForReporting() { return "io-manifest.xml"; }
        public String getURL() { return "file://io-manifest.xml"; }
        public String getParent() { return "."; }
        public boolean isDirectory() { return false; }
        public long size() { return 1; }
        public String getMimeType() { return "text/xml"; }
        public InputStream getInputStream() throws IOException { throw new IOException("boom"); }
        public byte[] toByteArray() throws IOException { throw new IOException("boom"); }
        public boolean isTextBased() { return true; }
        public long getLastModified() { return 0; }
        public void close() {}
        public boolean equals(Object o) { return o == this; }
        public int hashCode() { return 1; }
        public VirtualFile resolve(String relative) { return null; }
    }

    static final String VALID =
        "<?xml version=\"1.0\"?>\n" +
        "<components>\n" +
        "  <component id=\"Button\" class=\"mx.controls.Button\"/>\n" +
        "  <component id=\"NoClass\"/>\n" +
        "  <component id=\"Wild\" class=\"*\"/>\n" +
        "  <component id=\"Button\" class=\"other.Button\"/>\n" +
        "  <component class=\"mx.controls.Label\"/>\n" +
        "  <component id=\"Slash\" class=\"mx/controls/CheckBox\" lookupOnly=\"true\"/>\n" +
        "  <component id=\"BadLookup\" class=\"mx.controls.TextInput\" lookupOnly=\"maybe\"/>\n" +
        "</components>\n";

    public static void main(String[] args) throws Exception {
        ThreadLocalToolkit.setLocalizationManager(new LocalizationManager());
        ThreadLocalToolkit.setLogger(new ConsoleLogger());
        NameMappings mappings = new NameMappings();

        ManifestParser.parse(NS, null, mappings);
        ManifestParser.parse(NS, new LocalFile(new File("no-such-manifest.xml")), mappings);
        ManifestParser.parse(NS, new IoFile(), mappings);
        ManifestParser.parse(NS, new flex2.compiler.io.InMemoryFile(
            new ByteArrayInputStream(VALID.getBytes("UTF8")), VALID.length(),
            "mem-manifest.xml", "text/xml", 0L), mappings);

        File good = new File("manifest.xml");
        java.nio.file.Files.write(good.toPath(), VALID.getBytes("UTF8"));
        ManifestParser.parse(NS, new LocalFile(good), mappings);

        File bad = new File("bad-manifest.xml");
        java.nio.file.Files.write(bad.toPath(),
            "<components><component id=\"x\"></components>".getBytes("UTF8"));
        ManifestParser.parse(NS, new LocalFile(bad), mappings);

        System.out.println(mappings.lookupClassName(NS, "Button"));
        System.out.println(mappings.lookupClassName(NS, "Slash"));
    }
}
