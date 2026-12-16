package macromedia.asc.embedding;

import java.io.*;
import macromedia.asc.embedding.avmplus.ActionBlockEmitter;
import macromedia.asc.embedding.avmplus.GlobalBuilder;
import static macromedia.asc.embedding.avmplus.Features.*;
import macromedia.asc.semantics.Builder;
import macromedia.asc.semantics.ObjectValue;
import macromedia.asc.util.*;

/**
 * Same-package asc probe: drives Compiler.compile (package-private) with
 * es4_numerics=true and show_instructions=true, importing the playerglobal
 * ABC scripts extracted from the shipped playerglobal.swc. The stock mxmlc
 * pipeline forces es4_numerics=false and show_instructions=false, so the
 * decimal/instruction-printing emitter paths are otherwise unreachable.
 * Usage: AscProbe <file.as> <dialect-int> <import.abc>...
 */
public class AscProbe
{
    public static void main(String[] args) throws Exception
    {
        String filename = args[0];
        int dialect = Integer.parseInt(args[1]);
        Compiler.init();
        ContextStatics statics = new ContextStatics();
        statics.handler = new CompilerHandler();
        statics.dialect = dialect;
        statics.setAbcVersion(TARGET_AVM2);
        statics.es4_numerics = true;
        Context cx = new Context(statics);
        cx.setLanguage("EN");
        File f = new File(filename).getCanonicalFile();
        String pathspec = f.getParent();
        String scriptname = f.getName();
        if (scriptname.endsWith(".as")) scriptname = scriptname.substring(0, scriptname.length() - 3);
        cx.setPath(pathspec);
        cx.setScriptName(scriptname);
        ActionBlockEmitter emitter = new ActionBlockEmitter(cx, scriptname,
                new StringPrintWriter(), new StringPrintWriter(),
                true, false, false, false);
        cx.setEmitter(emitter);
        if (args.length > 2 && args[2].equals("APIVER")) emitter.apiVersioning();
        cx.setHandler(statics.handler);
        cx.config_vars = new ObjectList<ConfigVar>();
        Builder globalBuilder = new GlobalBuilder();
        ObjectValue global = new ObjectValue(cx, globalBuilder, null);
        ObjectList<String> imports = new ObjectList<String>();
        int firstImport = (args.length > 2 && args[2].equals("APIVER")) ? 3 : 2;
        for (int i = firstImport; i < args.length; i++) imports.push_back(args[i]);
        InputStream in = new BufferedInputStream(new FileInputStream(f));
        Compiler.compile(cx, global, in, f.getPath(), null, null, null, null,
                new ObjectList<CompilerPlug>(), false, false, false, false,
                false, false, false, false, imports);
        int errors = Compiler.status(cx);
        System.out.println("PROBE errors=" + errors);
        ByteList bytes = new ByteList();
        emitter.emit(bytes);
        System.out.println("PROBE abc-bytes=" + bytes.size());
        if (errors > 0) System.exit(2);
    }
}
