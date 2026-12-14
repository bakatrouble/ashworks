import java.io.*;
import java.lang.classfile.*;
import java.lang.classfile.constantpool.*;
import java.lang.classfile.instruction.*;
import java.lang.constant.*;
import java.nio.file.*;
import java.util.*;
import java.util.jar.*;

public class Triggers {
    static void emit(PrintWriter out, Set<String> seen, String cls, String kind,
                     String value, String method) {
        if (value == null) return;
        value = value.replace("\\", "\\\\").replace("\t", "\\t")
                     .replace("\n", "\\n").replace("\r", "\\r");
        String key = cls + "\t" + kind + "\t" + value + "\t" + method;
        if (seen.add(key)) out.println(key);
    }
    static boolean printable(String s) {
        if (s.isEmpty() || s.length() > 400) return false;
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (c < 0x20 && c != '\n' && c != '\r' && c != '\t') return false;
            if (c == 0x7f) return false;
        }
        return true;
    }
    public static void main(String[] args) throws Exception {
        Path outPath = Paths.get(args[0]);
        ClassFile cf = ClassFile.of();
        Set<String> seen = new HashSet<>();
        try (PrintWriter out = new PrintWriter(Files.newBufferedWriter(outPath))) {
            out.println("class\tkind\tvalue\tmethod");
            for (int ai = 1; ai < args.length; ai++) {
                Path jarPath = Paths.get(args[ai]);
                try (JarFile jar = new JarFile(jarPath.toFile())) {
                    Enumeration<JarEntry> en = jar.entries();
                    while (en.hasMoreElements()) {
                        JarEntry je = en.nextElement();
                        String n = je.getName();
                        if (!n.endsWith(".class") || n.equals("module-info.class")
                                || n.startsWith("META-INF/")) continue;
                        byte[] bytes;
                        try (InputStream in = jar.getInputStream(je)) { bytes = in.readAllBytes(); }
                        ClassModel cm;
                        try { cm = cf.parse(bytes); } catch (Exception ex) { continue; }
                        String cname = cm.thisClass().asInternalName();
                        for (MethodModel mm : cm.methods()) {
                            if (mm.code().isEmpty()) continue;
                            String method = mm.methodName().stringValue() + mm.methodType().stringValue();
                            for (CodeElement el : mm.code().get()) {
                                if (el instanceof ConstantInstruction ciEl) {
                                    ConstantDesc cd = ciEl.constantValue();
                                    if (cd instanceof String s) {
                                        if (printable(s)) emit(out, seen, cname, "string", s, method);
                                    } else if (cd instanceof Integer i) {
                                        if (i >= 0 && i <= 65535)
                                            emit(out, seen, cname, "int_const", i.toString(), method);
                                    }
                                } else if (el instanceof TableSwitchInstruction ts) {
                                    for (SwitchCase sc : ts.cases())
                                        emit(out, seen, cname, "switch", Integer.toString(sc.caseValue()), method);
                                } else if (el instanceof LookupSwitchInstruction ls) {
                                    for (SwitchCase sc : ls.cases())
                                        emit(out, seen, cname, "switch", Integer.toString(sc.caseValue()), method);
                                }
                            }
                        }
                    }
                }
            }
        }
        System.err.println("trigger rows written to " + outPath);
    }
}
