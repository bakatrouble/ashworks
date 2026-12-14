import java.io.*;
import java.lang.classfile.*;
import java.lang.classfile.constantpool.*;
import java.lang.classfile.instruction.*;
import java.lang.constant.*;
import java.nio.file.*;
import java.util.*;
import java.util.jar.*;
public class Reach {
    record MKey(String owner, String name, String desc) {}
    static class MethodInfo {
        String owner, name, desc;
        int flags;
        boolean hasCode;
        java.util.SortedSet<Integer> lines = new java.util.TreeSet<>();
        MethodInfo(String owner, String name, String desc, int flags, boolean hasCode) {
            this.owner = owner; this.name = name; this.desc = desc;
            this.flags = flags; this.hasCode = hasCode;
        }
        MKey key() { return new MKey(owner, name, desc); }
    }
    static class ClassInfo {
        String name;
        String superName;
        List<String> interfaces = new ArrayList<>();
        Map<String, MethodInfo> methods = new HashMap<>();
        Map<String, MethodInfo> byKey = new HashMap<>();
        Set<String> fields = new HashSet<>();
    }
    static Map<String, ClassInfo> classes = new HashMap<>();
    static Map<MKey, MethodInfo> methods = new HashMap<>();
    static Map<String, List<String>> subtypeCache = new HashMap<>();
    static Set<MKey> reachable = new HashSet<>();
    static Deque<MKey> queue = new ArrayDeque<>();
    static Map<MKey, Integer> depth = new HashMap<>();
    static int currentDepth = -1;
    static String desc(ClassEntry e) { return e == null ? null : e.asInternalName(); }
    public static void main(String[] args) throws Exception {
        String rootOut = args[0];
        int projectJarCount = Integer.parseInt(args[1]);
        Set<String> velocityMethods = new HashSet<>();
        if (!args[2].equals("-")) {
            for (String line : Files.readAllLines(Paths.get(args[2]))) {
                String s = line.trim();
                if (!s.isEmpty()) velocityMethods.add(s);
            }
        }
        List<Path> jars = new ArrayList<>();
        for (int i = 3; i < args.length; i++) jars.add(Paths.get(args[i]));
        ClassFile cf = ClassFile.of();
        for (int ji = 0; ji < jars.size(); ji++) {
            Path jarPath = jars.get(ji);
            boolean isProjectJar = ji < projectJarCount;
            try (JarFile jar = new JarFile(jarPath.toFile())) {
                Enumeration<JarEntry> en = jar.entries();
                while (en.hasMoreElements()) {
                    JarEntry je = en.nextElement();
                    String n = je.getName();
                    if (!n.endsWith(".class") || n.equals("module-info.class") || n.startsWith("META-INF/")) continue;
                    byte[] bytes;
                    try (InputStream in = jar.getInputStream(je)) { bytes = in.readAllBytes(); }
                    ClassModel cm;
                    try { cm = cf.parse(bytes); } catch (Exception ex) { continue; }
                    String cname = cm.thisClass().asInternalName();
                    if (classes.containsKey(cname)) continue;
                    ClassInfo ci = new ClassInfo();
                    ci.name = cname;
                    ci.superName = cm.superclass().map(Reach::desc).orElse(null);
                    for (ClassEntry ce : cm.interfaces()) ci.interfaces.add(ce.asInternalName());
                    for (FieldModel fm : cm.fields()) {
                        ci.fields.add(fm.fieldName().stringValue() + fm.fieldType().stringValue());
                    }
                    for (MethodModel mm : cm.methods()) {
                        String name = mm.methodName().stringValue();
                        String md = mm.methodType().stringValue();
                        MethodInfo mi = new MethodInfo(cname, name, md, mm.flags().flagsMask(), mm.code().isPresent());
                        if (mm.code().isPresent()) {
                            for (CodeElement ce : mm.code().get()) {
                                if (ce instanceof LineNumber ln) mi.lines.add(ln.line());
                            }
                        }
                        ci.methods.put(name + md, mi);
                        ci.byKey.put(name + md, mi);
                        methods.put(mi.key(), mi);
                    }
                    classes.put(cname, ci);
                    classBytes.put(cname, bytes);
                    if (!isProjectJar) externalClassNames.add(cname);
                }
            }
        }
        System.err.println("classes=" + classes.size() + " methods=" + methods.size());
        // roots
        addRoot(new MKey("flex2/tools/Mxmlc", "main", "([Ljava/lang/String;)V"));
        addRoot(new MKey("flex2/tools/Mxmlc", "mxmlc", "([Ljava/lang/String;)V"));
        addRoot(new MKey("flex2/tools/WebTierAPI", "compile",
            "(Lflex2/compiler/io/VirtualFile;Lflex2/compiler/common/Configuration;Lflex2/compiler/swc/SwcCache;Ljava/util/Map;)Lflex2/tools/Target;"));
        // Velocity templates invoke public model methods reflectively (both
        // $obj.method() and bean-property getters/is-getters). Root public
        // project methods whose names occur in the .vm templates.
        int velocityRoots = 0;
        if (!velocityMethods.isEmpty()) {
            for (ClassInfo rci : classes.values()) {
                if (externalClassNames.contains(rci.name)) continue;
                for (MethodInfo rm : rci.methods.values()) {
                    if ((rm.flags & 0x0001) != 0 && rm.hasCode && velocityMethods.contains(rm.name)) {
                        addRoot(rm.key());
                        velocityRoots++;
                    }
                }
            }
        }
        System.err.println("velocity roots=" + velocityRoots);
        // Some known reflection / service families: explicitly add roots discovered by literal class names below.
        int processed = 0;
        while (!queue.isEmpty()) {
            MKey k = queue.removeFirst();
            currentDepth = depth.getOrDefault(k, 0);
            MethodInfo mi = methods.get(k);
            if (mi == null || !mi.hasCode) continue;
            processed++;
            // We need instruction list; cache code elements per method separately.
            List<CodeElement> elems = codeOf(mi);
            if (elems == null) continue;
            List<String> classLits = new ArrayList<>();
            boolean hasRegisterCall = false;
            for (CodeElement el : elems) {
                if (el instanceof InvokeInstruction inv) {
                    String owner = inv.owner().asInternalName();
                    String name = inv.name().stringValue();
                    String d = inv.type().stringValue();
                    if (name.toLowerCase().contains("register")) hasRegisterCall = true;
                    if (owner.equals("java/lang/Class") && (name.equals("getMethod") || name.equals("getMethods")
                            || name.equals("getDeclaredMethod") || name.equals("getDeclaredMethods"))) {
                        // ConfigurationBuffer reflects over public methods of configuration classes
                        // discovered from Configuration.class and child getter return types
                        // (ConfigurationBuffer.java:103,442-452,478,522,566). Root public methods of
                        // loaded configuration classes, including nested info classes.
                        for (ClassInfo rci : classes.values()) {
                            if (!externalClassNames.contains(rci.name)
                                    && (rci.name.endsWith("Configuration") || rci.name.contains("Configuration$"))) {
                                for (MethodInfo rm : rci.methods.values()) {
                                    if ((rm.flags & 0x0001) != 0 && rm.hasCode) addRoot(rm.key());
                                }
                            }
                        }
                    }
                    boolean isStatic = inv.opcode() == Opcode.INVOKESTATIC;
                    boolean isSpecial = inv.opcode() == Opcode.INVOKESPECIAL;
                    if (isStatic || isSpecial) {
                        addResolved(owner, name, d);
                    } else {
                        addResolved(owner, name, d);
                        // virtual / interface dispatch to implementations in all loaded subtypes
                        // (including inherited implementations resolved through superclasses)
                        for (String sub : subtypes(owner)) {
                            MethodInfo impl = resolve(sub, name, d);
                            if (impl != null) addRoot(impl.key());
                        }
                    }
                    addClinit(owner);
                } else if (el instanceof NewObjectInstruction ni) {
                    addClinit(ni.className().asInternalName());
                } else if (el instanceof FieldInstruction fi) {
                    String fieldOwner = fi.owner().asInternalName();
                    addClinit(fieldOwner);
                    String decl = resolveField(fieldOwner, fi.name().stringValue(), fi.type().stringValue());
                    if (decl != null) addClinit(decl);
                } else if (el instanceof InvokeDynamicInstruction idi) {
                    BootstrapMethodEntry bsm = idi.invokedynamic().bootstrap();
                    for (LoadableConstantEntry arg : bsm.arguments()) {
                        if (arg instanceof MethodHandleEntry mh) {
                            MemberRefEntry ref = mh.reference();
                            addResolved(ref.owner().asInternalName(), ref.name().stringValue(), ref.type().stringValue());
                        }
                    }
                } else if (el instanceof ConstantInstruction ciEl) {
                    ConstantDesc cd = ciEl.constantValue();
                    if (cd instanceof String s) {
                        // Reflection literal class names: when a string literal is exactly a loaded
                        // class name, root that class conservatively (Class.forName/newInstance/etc).
                        String internal = s.replace('.', '/');
                        if (classes.containsKey(internal)) {
                            reflectionRoot(internal);
                        }
                    } else if (cd instanceof DirectMethodHandleDesc mh) {
                        if (mh.refKind() >= 5 && mh.refKind() <= 9) {
                            String owner = mh.owner().descriptorString();
                            if (owner.startsWith("L") && owner.endsWith(";")) owner = owner.substring(1, owner.length() - 1);
                            addResolved(owner.replace('.', '/'), mh.methodName(), mh.lookupDescriptor());
                        }
                    } else if (cd instanceof DynamicConstantDesc<?> dc) {
                        // constant dynamic rare; ignore
                    } else if (cd instanceof ClassDesc cdesc) {
                        String s = cdesc.descriptorString();
                        if (s.startsWith("L") && s.endsWith(";")) {
                            classLits.add(s.substring(1, s.length() - 1));
                        }
                    }
                }
            }
            if (hasRegisterCall) {
                // Class literals passed to register* APIs are instantiated reflectively
                // (e.g. FXGParser.registerElementNode, FXGCompiler.java:552/556).
                for (String cl : classLits) {
                    ClassInfo rci = classes.get(cl);
                    if (rci == null || externalClassNames.contains(cl)) continue;
                    addClinit(cl);
                    for (MethodInfo rm : rci.methods.values()) {
                        if (rm.name.equals("<init>")) addRoot(rm.key());
                    }
                }
            }
        }
        System.err.println("reachable methods=" + reachable.size() + " processed=" + processed);
        // Output all methods with reachable flag.
        try (PrintWriter out = new PrintWriter(Files.newBufferedWriter(Paths.get(rootOut)))) {
            out.println("owner\tname\tdesc\treachable\thas_code\tlines\tdepth");
            List<MethodInfo> all = new ArrayList<>(methods.values());
            all.sort(Comparator.comparing((MethodInfo m) -> m.owner).thenComparing(m -> m.name).thenComparing(m -> m.desc));
            for (MethodInfo mi : all) {
                int d = depth.getOrDefault(mi.key(), -1);
                out.println(mi.owner + "\t" + mi.name + "\t" + mi.desc + "\t" + (reachable.contains(mi.key()) ? 1 : 0) + "\t" + (mi.hasCode ? 1 : 0) + "\t" + mi.lines.stream().map(String::valueOf).collect(java.util.stream.Collectors.joining(",")) + "\t" + d);
            }
        }
    }
    // Map class name to its parsed ClassModel is not retained; re-open from jar bytes cache instead.
    static Map<String, byte[]> classBytes = new HashMap<>();
    static Map<String, ClassModel> classModels = new HashMap<>();
    // We reparse lazily from bytes when first needed.
    static ClassFile CF = ClassFile.of();
    static List<CodeElement> codeOf(MethodInfo mi) {
        // Find through cached class model.
        ClassModel cm = classModels.get(mi.owner);
        if (cm == null) {
            byte[] b = classBytes.get(mi.owner);
            if (b == null) return null;
            try { cm = CF.parse(b); } catch (Exception e) { return null; }
            classModels.put(mi.owner, cm);
        }
        for (MethodModel mm : cm.methods()) {
            if (mm.methodName().stringValue().equals(mi.name) && mm.methodType().stringValue().equals(mi.desc)) {
                return mm.code().map(CodeModel::elementList).orElse(null);
            }
        }
        return null;
    }
    static void addRoot(MKey k) {
        MethodInfo mi = methods.get(k);
        if (mi == null) return;
        if (reachable.add(k)) {
            depth.putIfAbsent(k, currentDepth < 0 ? 0 : currentDepth + 1);
            queue.addLast(k);
            if (seenCallbackClasses.add(mi.owner)) {
                for (MethodInfo cb : callbacksOf(mi.owner)) addRoot(cb.key());
            }
        }
    }
    static Set<String> seenCallbackClasses = new HashSet<>();
    static Set<String> externalClassNames = new HashSet<>();
    static Map<String, List<MethodInfo>> callbackCache = new HashMap<>();
    static List<MethodInfo> callbacksOf(String cname) {
        return callbackCache.computeIfAbsent(cname, c -> {
            List<MethodInfo> res = new ArrayList<>();
            ClassInfo ci = classes.get(c);
            if (ci == null) return res;
            // Collect methods declared in external (jar or JDK) ancestors.
            Set<String> extKeys = new HashSet<>();
            Deque<String> dq = new ArrayDeque<>();
            Set<String> seen = new HashSet<>();
            if (ci.superName != null) dq.add(ci.superName);
            dq.addAll(ci.interfaces);
            while (!dq.isEmpty()) {
                String a = dq.removeFirst();
                if (!seen.add(a)) continue;
                boolean loaded = classes.containsKey(a);
                if (loaded && !externalClassNames.contains(a)) {
                    // Project ancestor: keep walking its types for external interfaces,
                    // but its own methods are ordinary dispatch targets.
                    ClassInfo ai = classes.get(a);
                    if (ai.superName != null) dq.add(ai.superName);
                    dq.addAll(ai.interfaces);
                    continue;
                }
                if (loaded) {
                    ClassInfo ai = classes.get(a);
                    for (MethodInfo mm : ai.methods.values()) extKeys.add(mm.name + mm.desc);
                    if (ai.superName != null) dq.add(ai.superName);
                    dq.addAll(ai.interfaces);
                } else {
                    ClassModel em = externalModel(a);
                    if (em == null) continue;
                    for (MethodModel mm : em.methods()) {
                        extKeys.add(mm.methodName().stringValue() + mm.methodType().stringValue());
                    }
                    em.superclass().ifPresent(ce -> dq.add(ce.asInternalName()));
                    for (ClassEntry ce : em.interfaces()) dq.add(ce.asInternalName());
                }
            }
            for (MethodInfo m : ci.methods.values()) {
                if ((m.flags & 0x0008) != 0) continue; // static
                if (extKeys.contains(m.name + m.desc)) res.add(m);
            }
            return res;
        });
    }
    static Map<String, ClassModel> externalModels = new HashMap<>();
    static Map<String, Boolean> externalMisses = new HashMap<>();
    static ClassModel externalModel(String cname) {
        if (externalModels.containsKey(cname)) return externalModels.get(cname);
        if (Boolean.TRUE.equals(externalMisses.get(cname))) return null;
        try (InputStream in = ClassLoader.getSystemResourceAsStream(cname + ".class")) {
            if (in == null) { externalMisses.put(cname, true); return null; }
            ClassModel cm = CF.parse(in.readAllBytes());
            externalModels.put(cname, cm);
            return cm;
        } catch (Exception e) {
            externalMisses.put(cname, true);
            return null;
        }
    }
    static void addResolved(String owner, String name, String d) {
        MethodInfo mi = resolve(owner, name, d);
        if (mi != null) addRoot(mi.key());
        else {
            // target may be in parent class/interface
            addRoot(new MKey(owner, name, d));
        }
    }
    static MethodInfo resolve(String owner, String name, String d) {
        Set<String> seen = new HashSet<>();
        Deque<String> dq = new ArrayDeque<>();
        dq.add(owner);
        while (!dq.isEmpty()) {
            String c = dq.removeFirst();
            if (!seen.add(c)) continue;
            ClassInfo ci = classes.get(c);
            if (ci == null) continue;
            MethodInfo mi = ci.byKey.get(name + d);
            if (mi != null) return mi;
            if (ci.superName != null) dq.addLast(ci.superName);
            dq.addAll(ci.interfaces);
        }
        return null;
    }
    static String resolveField(String owner, String name, String d) {
        Set<String> seen = new HashSet<>();
        Deque<String> dq = new ArrayDeque<>();
        dq.add(owner);
        while (!dq.isEmpty()) {
            String c = dq.removeFirst();
            if (!seen.add(c)) continue;
            ClassInfo ci = classes.get(c);
            if (ci == null) continue;
            if (ci.fields.contains(name + d)) return c;
            if (ci.superName != null) dq.addLast(ci.superName);
            dq.addAll(ci.interfaces);
        }
        return null;
    }
    static void addClinit(String owner) {
        ClassInfo ci = classes.get(owner);
        if (ci == null) return;
        MethodInfo cl = ci.byKey.get("<clinit>()V");
        if (cl != null) addRoot(cl.key());
    }
    static List<String> subtypes(String owner) {
        return subtypeCache.computeIfAbsent(owner, o -> {
            List<String> res = new ArrayList<>();
            for (ClassInfo ci : classes.values()) {
                if (isSubtype(ci.name, o)) res.add(ci.name);
            }
            return res;
        });
    }
    static boolean isSubtype(String c, String target) {
        if (c.equals(target)) return true;
        Deque<String> dq = new ArrayDeque<>();
        Set<String> seen = new HashSet<>();
        dq.add(c);
        while (!dq.isEmpty()) {
            String x = dq.removeFirst();
            if (!seen.add(x)) continue;
            if (x.equals(target)) return true;
            ClassInfo ci = classes.get(x);
            if (ci == null) continue;
            if (ci.superName != null) dq.addLast(ci.superName);
            dq.addAll(ci.interfaces);
        }
        return false;
    }
    static void reflectionRoot(String internal) {
        ClassInfo ci = classes.get(internal);
        if (ci == null) return;
        for (MethodInfo mi : ci.methods.values()) addRoot(mi.key());
    }
}
