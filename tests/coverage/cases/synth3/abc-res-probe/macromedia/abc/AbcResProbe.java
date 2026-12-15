package macromedia.abc;

import java.io.File;
import java.nio.file.Files;
import java.util.Arrays;

import macromedia.asc.embedding.avmplus.ActionBlockConstants;
import macromedia.asc.util.Decimal128;

/**
 * Residual macromedia.abc probe (synth3), disjoint from abctools/abc-probe:
 *  - ConstantPool.get(index,kind) every kind arm + getDecimal via a crafted
 *    decimal pool + getGeneralMultiname/getQName/getMultiName over every
 *    multiname kind (RTQname/RTQnameL/MultinameL/TypeName...) in a crafted
 *    pool, each call isolated in its own try/catch.
 *  - Decoder$Opcodes.decode over a crafted bytecode stream per opcode
 *    (operand bytes are 0x01 varints/S24s, then bkpt filler), decoded with
 *    OpcodeVisitor, Printer.ABCVisitor and Encoder (pass 1 primed via
 *    methodInfo) - reaches opcode arms no AS3 fixture emits.
 *  - Encoder direct visitor arms: methodInfo optional-value kind switch,
 *    slotTrait value-kind switch, metadataInfo null/removeMetadata arms,
 *    trait metadata-flag clearing.
 */
public class AbcResProbe {
    interface R { void run() throws Throwable; }
    static void t(R r) { try { r.run(); } catch (Throwable ignored) { } }

    // CONSTANT_* values (ActionBlockConstants)
    static final int K_UTF8 = 0x01, K_DEC = 0x02, K_INT = 0x03, K_UINT = 0x04,
        K_DBL = 0x06, K_QNAME = 0x07, K_NS = 0x08, K_MN = 0x09, K_FALSE = 0x0A,
        K_TRUE = 0x0B, K_NULL = 0x0C, K_QNAMEA = 0x0D, K_MNA = 0x0E,
        K_RTQ = 0x0F, K_RTQA = 0x10, K_RTQL = 0x11, K_RTQLA = 0x12,
        K_NSET = 0x15, K_PKNS = 0x16, K_MNL = 0x1B, K_MNLA = 0x1C, K_TYPE = 0x1D;

    static void putStr(BytecodeBuffer b, String s) throws Exception {
        byte[] bytes = s.getBytes("UTF-8");
        b.writeU32(bytes.length);
        for (byte x : bytes) b.writeU8(x);
    }

    static ConstantPool craftedPool() throws Exception {
        BytecodeBuffer b = new BytecodeBuffer(512);
        // ints: [1, 42] (index1 used as nsset idx by MultinameL get())
        b.writeU32(3); b.writeU32(1); b.writeU32(42);
        // uints: [9]
        b.writeU32(2); b.writeU32(9);
        // doubles: [1.5]
        b.writeU32(2); b.writeDouble(1.5);
        // decimals: [1.5m]
        b.writeU32(2);
        for (byte x : new Decimal128("1.5").toIEEE()) b.writeU8(x);
        // strings: ["alpha", "beta"]
        b.writeU32(3); putStr(b, "alpha"); putStr(b, "beta");
        // namespaces: [PackageNamespace "alpha"]
        b.writeU32(2); b.writeU8(K_PKNS); b.writeU32(1);
        // namespace sets: [{1}]
        b.writeU32(2); b.writeU32(1); b.writeU32(1);
        // multinames 1..11 (see class doc)
        b.writeU32(12);
        b.writeU8(K_QNAME);  b.writeU32(1); b.writeU32(1);          // 1
        b.writeU8(K_QNAMEA); b.writeU32(1); b.writeU32(2);          // 2
        b.writeU8(K_MN);     b.writeU32(1); b.writeU32(1);          // 3
        b.writeU8(K_MNA);    b.writeU32(2); b.writeU32(1);          // 4
        b.writeU8(K_RTQ);    b.writeU32(1);                         // 5
        b.writeU8(K_RTQA);   b.writeU32(2);                         // 6
        b.writeU8(K_RTQL);                                        // 7
        b.writeU8(K_RTQLA);                                       // 8
        b.writeU8(K_MNL);    b.writeU32(1);                         // 9
        b.writeU8(K_MNLA);   b.writeU32(1);                         // 10
        b.writeU8(K_TYPE);   b.writeU32(1); b.writeU32(2);
        b.writeU32(1); b.writeU32(3);                               // 11
        return new ConstantPool(b, true);
    }

    static void poolMatrix(ConstantPool cp, String tag) {
        int[] kinds = { K_UTF8, K_DEC, K_INT, K_UINT, K_DBL, K_QNAME, K_QNAMEA,
            K_MN, K_MNA, K_RTQ, K_RTQA, K_RTQL, K_RTQLA, K_MNL, K_MNLA, K_TYPE,
            K_FALSE, K_TRUE, K_NULL, K_NS, 0x05, K_PKNS, 0x17, 0x18, 0x19, 0x1A,
            K_NSET, 0x7F, 0 };
        for (int kind : kinds) {
            for (int i = 0; i < 12; i++) {
                final int idx = i, k = kind;
                t(() -> cp.get(idx, k));
            }
        }
        for (int i = 0; i < 12; i++) {
            final int idx = i;
            t(() -> cp.getGeneralMultiname(idx));
            t(() -> cp.getQName(idx));
            t(() -> cp.getMultiName(idx));
            t(() -> cp.getString(idx));
            t(() -> cp.getInt(idx));
            t(() -> cp.getLong(idx));
            t(() -> cp.getDouble(idx));
            t(() -> cp.getDecimal(idx));
            t(() -> cp.getNamespaceName(idx));
            t(() -> cp.getNamespaceKind(idx));
            t(() -> cp.getNamespaceSet(idx));
        }
        System.out.println(tag + " pool matrix done size=" + cp.size());
    }

    static void writePool(BytecodeBuffer b) throws Exception {
        b.writeU32(3); b.writeU32(1); b.writeU32(42);
        b.writeU32(2); b.writeU32(9);
        b.writeU32(2); b.writeDouble(1.5);
        b.writeU32(2);
        for (byte x : new Decimal128("1.5").toIEEE()) b.writeU8(x);
        b.writeU32(3); putStr(b, "alpha"); putStr(b, "beta");
        b.writeU32(2); b.writeU8(K_PKNS); b.writeU32(1);
        b.writeU32(2); b.writeU32(1); b.writeU32(1);
        b.writeU32(12);
        b.writeU8(K_QNAME);  b.writeU32(1); b.writeU32(1);
        b.writeU8(K_QNAMEA); b.writeU32(1); b.writeU32(2);
        b.writeU8(K_MN);     b.writeU32(1); b.writeU32(1);
        b.writeU8(K_MNA);    b.writeU32(2); b.writeU32(1);
        b.writeU8(K_RTQ);    b.writeU32(1);
        b.writeU8(K_RTQA);   b.writeU32(2);
        b.writeU8(K_RTQL);
        b.writeU8(K_RTQLA);
        b.writeU8(K_MNL);    b.writeU32(1);
        b.writeU8(K_MNLA);   b.writeU32(1);
        b.writeU8(K_TYPE);   b.writeU32(1); b.writeU32(2);
        b.writeU32(1); b.writeU32(3);
    }

    static void writeTraits(BytecodeBuffer b, boolean instanceTraits) {
        if (instanceTraits) {
            b.writeU32(6);
            b.writeU32(1); b.writeU8(0x02); b.writeU32(1); b.writeU32(1); // Getter
            b.writeU32(2); b.writeU8(0x03); b.writeU32(1); b.writeU32(1); // Setter
            b.writeU32(1); b.writeU8(0x40); b.writeU32(1); b.writeU32(1);
            b.writeU32(1); b.writeU8(0x01); b.writeU32(1); b.writeU32(1); // Var+md
            b.writeU32(2); b.writeU8(0x06); b.writeU32(1); b.writeU32(1);
            b.writeU32(0);                                                // Const
            b.writeU32(1); b.writeU8(0x41); b.writeU32(1); b.writeU32(1);
            b.writeU32(0);                                                // Method+md0
            b.writeU32(2); b.writeU8(0x05); b.writeU32(1); b.writeU32(1); // Function
        } else {
            b.writeU32(2);
            b.writeU32(1); b.writeU8(0x04); b.writeU32(0); b.writeU32(0); // Class
            b.writeU32(2); b.writeU8(0x02); b.writeU32(0); b.writeU32(1); // Getter
        }
    }

    static byte[] craftedGetterAbc() throws Exception {
        BytecodeBuffer b = new BytecodeBuffer(1024);
        b.writeU16(17); b.writeU16(46);
        writePool(b);
        // method_info: 2 entries, no params/optionals
        b.writeU32(2);
        for (int i = 0; i < 2; i++) {
            b.writeU32(0); b.writeU32(0); b.writeU32(0); b.writeU8(0);
        }
        // metadata_info: 1 entry, 1 key/value pair
        b.writeU32(1); b.writeU32(1); b.writeU32(1); b.writeU32(1); b.writeU32(2);
        // instances+classes: 1 instance (sealed|protected flags), 1 class
        b.writeU32(1);
        b.writeU32(1); b.writeU32(1); b.writeU8(0x01 | 0x08); b.writeU32(1);
        b.writeU32(1); b.writeU32(3);
        b.writeU32(1);
        writeTraits(b, true);
        b.writeU32(1);
        writeTraits(b, false);
        // scripts: 1 script with a Method trait
        b.writeU32(1); b.writeU32(1);
        b.writeU32(1);
        b.writeU32(1); b.writeU8(0x01); b.writeU32(0); b.writeU32(1);
        // method_bodies: 1 body, code = returnvoid, no exceptions/traits
        b.writeU32(1);
        b.writeU32(1); b.writeU32(1); b.writeU32(1); b.writeU32(1); b.writeU32(1);
        b.writeU32(1); b.writeU8(0x47);
        b.writeU32(0);
        b.writeU32(0);
        java.io.ByteArrayOutputStream baos = new java.io.ByteArrayOutputStream();
        b.writeTo(baos);
        return baos.toByteArray();
    }

    static void streamAll(Decoder d, Visitor v, boolean encoderPasses, Encoder enc) {
        for (int op = 1; op <= 255; op++) {
            byte[] s = new byte[64];
            Arrays.fill(s, (byte) 1);
            s[0] = (byte) op;
            t(() -> {
                Decoder.Opcodes ops = d.new Opcodes(new BytecodeBuffer(s));
                if (encoderPasses) {
                    // startMethodBody primes opcodePass=1 + currentBuffer.
                    enc.startMethodBody(0, 1, 1, 1, 1, 0, 0);
                    ops.decode(0, s.length, v);
                    t(enc::endOpcodes);
                    ops.decode(0, s.length, v);
                    t(enc::endOpcodes);
                    t(enc::endMethodBody);
                } else {
                    ops.decode(0, s.length, v);
                }
            });
        }
    }

    public static void main(String[] args) throws Exception {
        ConstantPool crafted = craftedPool();
        // typed getters on the crafted pool (valid indices + index 0)
        t(() -> crafted.getDecimal(1).toString());
        t(() -> crafted.getDecimal(0).toString());
        poolMatrix(crafted, "crafted");

        byte[] rich1 = Files.readAllBytes(new File(args[0]).toPath());
        Decoder d = new Decoder(new BytecodeBuffer(rich1));
        poolMatrix(d.constantPool, "rich1");
        if (args.length > 1) {
            byte[] rich2 = Files.readAllBytes(new File(args[1]).toPath());
            Decoder d2 = new Decoder(new BytecodeBuffer(rich2));
            poolMatrix(d2.constantPool, "rich2");
        }

        // Decoder$Opcodes over crafted per-opcode streams.
        streamAll(d, new OpcodeVisitor(), false, null);
        streamAll(d, new Printer.ABCVisitor(d), false, null);

        // Encoder primed at opcodePass=1 via methodInfo (Encoder.methodInfo sets it).
        Encoder enc = new Encoder(d.majorVersion, d.minorVersion);
        enc.addConstantPools(new ConstantPool[] { d.constantPool });
        enc.configure(new Decoder[] { d });
        // methodInfo optional-value kind switch: every CONSTANT_* kind.
        int[] valueKinds = { K_UTF8, K_INT, K_UINT, K_DBL, K_DEC, K_NS, 0x05,
            K_PKNS, 0x17, 0x18, 0x19, 0x1A, K_QNAME, K_QNAMEA, K_MN, K_MNA,
            K_TYPE, K_NSET, 0, K_FALSE, K_TRUE, K_NULL, 0x7F };
        int[] values = new int[valueKinds.length];
        Arrays.fill(values, 1);
        int optFlag = ActionBlockConstants.METHOD_HasOptional
            | ActionBlockConstants.METHOD_HasParamNames;
        t(() -> enc.methodInfo(0, null, 0, 0, null, null, null));
        // Per-kind optional values: one bad kind must not abort the rest
        // of the value-kind switch (the merged Rich pool has no decimals).
        for (int vk : valueKinds) {
            final int k = vk;
            t(() -> enc.methodInfo(0, new int[] { 1 }, 1, optFlag,
                new int[] { 1 }, new int[] { k }, new int[] { 1 }));
        }
        t(() -> enc.methodInfo(0, new int[] { 1 }, 1,
            ActionBlockConstants.METHOD_HasOptional, null, null, null));
        t(() -> enc.methodInfo(0, new int[] { 1, 1 }, 1, optFlag, values, valueKinds,
            new int[] { 1, 2 }));
        // Instance/class/script framing primes Encoder.currentBuffer for
        // the direct trait calls below (startInstance/startClass/startScript).
        t(() -> enc.startInstance(1, 1, false, false, false, null, 0, 0));
        t(enc::endInstance);
        t(() -> enc.startInstance(1, 1, true, true, true, new int[] { 1 }, 0, 1));
        t(enc::endInstance);
        t(() -> enc.startClass(1, 0));
        t(enc::endClass);
        t(() -> enc.startScript(0));
        t(enc::endScript);
        t(() -> enc.startInstance(1, 1, false, false, false, null, 0, 0));
        // slotTrait value-kind switch + trait metadata flag clearing.
        int[] allKinds = { 0, K_UTF8, K_INT, K_UINT, K_DBL, K_DEC, K_NS, K_QNAME,
            K_MN, K_TYPE, K_NSET, K_FALSE, K_TRUE, K_NULL, 0x7F };
        for (int vk : allKinds) {
            final int k = vk;
            t(() -> enc.slotTrait(0, 1, 1, 1, 1, k, null));
            t(() -> enc.slotTrait(0x40, 1, 1, 1, 0, k, new int[0]));
            t(() -> enc.slotTrait(0x40, 1, 1, 1, 1, k, new int[] { 1 }));
        }
        t(() -> enc.functionTrait(0x40, 1, 1, 0, null));
        t(() -> enc.functionTrait(0x40, 1, 1, 0, new int[] { 1 }));
        t(() -> enc.methodTrait(0x40, 1, 0, 0, null));
        t(() -> enc.classTrait(0x40, 1, 1, 0, null));
        t(() -> enc.metadataInfo(0, 1, null, null));
        t(() -> enc.metadataInfo(1, 1, new int[] { 1, 2 }, new int[] { 2 }));
        // Full table decode through the encoder (traits, instances, scripts).
        t(() -> { for (int i = 0; i < d.methodInfo.size(); i++) d.methodInfo.decode(i, enc); });
        t(() -> { for (int i = 0; i < d.metadataInfo.size(); i++) d.metadataInfo.decode(i, enc); });
        t(() -> { for (int i = 0; i < d.classInfo.size(); i++) d.classInfo.decode(i, enc); });
        t(() -> { for (int i = 0; i < d.scriptInfo.size(); i++) d.scriptInfo.decode(i, enc); });
        // Crafted opcode streams through the encoder in pass 1.
        streamAll(d, enc, true, enc);
        // removeMetadata arm (after the main encoder work: it latches).
        t(enc::removeMetadata);
        t(() -> enc.metadataInfo(2, 1, null, null));
        t(() -> enc.addMetadataToKeep("alpha"));
        t(() -> enc.addMetadataToKeep("beta"));
        t(() -> enc.metadataInfo(3, 2, new int[] { 1 }, null));

        // disableDebugging arms on a fresh encoder (latches nativeName=0 etc).
        Encoder enc2 = new Encoder(d.majorVersion, d.minorVersion);
        enc2.addConstantPools(new ConstantPool[] { d.constantPool });
        enc2.configure(new Decoder[] { d });
        t(enc2::disableDebugging);
        t(() -> enc2.methodInfo(0, new int[] { 1 }, 1, optFlag, values, valueKinds,
            new int[] { 1 }));

        t(enc::endInstance);

        // Encoder peephole sequences (opat/rewind arms): each sequence is
        // decoded through the primed encoder in pass 1 then pass 2.
        t(() -> {
            byte[][] seqs = {
                { (byte) ActionBlockConstants.OP_pushundefined, (byte) ActionBlockConstants.OP_returnvalue },
                { (byte) ActionBlockConstants.OP_coerce_a, (byte) ActionBlockConstants.OP_add, (byte) ActionBlockConstants.OP_returnvalue },
                { (byte) ActionBlockConstants.OP_coerce_a, (byte) ActionBlockConstants.OP_convert_s },
                { (byte) ActionBlockConstants.OP_pushstring, 1, (byte) ActionBlockConstants.OP_add, (byte) ActionBlockConstants.OP_convert_s },
                { (byte) ActionBlockConstants.OP_pushbyte, 1, (byte) ActionBlockConstants.OP_subtract },
                { (byte) ActionBlockConstants.OP_pushbyte, 1, (byte) ActionBlockConstants.OP_subtract_i },
                { (byte) ActionBlockConstants.OP_pushbyte, 1, (byte) ActionBlockConstants.OP_subtract_p, 1 },
                { (byte) ActionBlockConstants.OP_getlocal, 1, (byte) ActionBlockConstants.OP_increment_i, (byte) ActionBlockConstants.OP_setlocal, 1 },
                { (byte) ActionBlockConstants.OP_getlocal, 2, (byte) ActionBlockConstants.OP_increment, (byte) ActionBlockConstants.OP_setlocal, 2 },
                { (byte) ActionBlockConstants.OP_getlocal1, (byte) ActionBlockConstants.OP_increment_i, (byte) ActionBlockConstants.OP_setlocal1 },
                { (byte) ActionBlockConstants.OP_getlocal1, (byte) ActionBlockConstants.OP_increment, (byte) ActionBlockConstants.OP_setlocal1 },
                { (byte) ActionBlockConstants.OP_getlocal2, (byte) ActionBlockConstants.OP_increment_i, (byte) ActionBlockConstants.OP_setlocal2 },
                { (byte) ActionBlockConstants.OP_getlocal2, (byte) ActionBlockConstants.OP_increment, (byte) ActionBlockConstants.OP_setlocal2 },
                { (byte) ActionBlockConstants.OP_getlocal3, (byte) ActionBlockConstants.OP_increment_i, (byte) ActionBlockConstants.OP_setlocal3 },
                { (byte) ActionBlockConstants.OP_getlocal3, (byte) ActionBlockConstants.OP_increment, (byte) ActionBlockConstants.OP_setlocal3 },
            };
            for (byte[] s : seqs) {
                t(() -> {
                    enc.startMethodBody(0, 1, 1, 1, 1, 0, 0);
                    Decoder.Opcodes ops2 = d.new Opcodes(new BytecodeBuffer(s));
                    ops2.decode(0, s.length, enc);
                    t(enc::endOpcodes);
                    ops2.decode(0, s.length, enc);
                    t(enc::endOpcodes);
                    t(enc::endMethodBody);
                });
            }
        });

        // Crafted getter/setter ABC: Printer beginGetter/beginSetter and
        // Encoder trait decode arms over Decoder-scanned trait kinds.
        // Each table decode is isolated so one failure cannot skip the rest.
        t(() -> {
            Decoder d3 = new Decoder(new BytecodeBuffer(craftedGetterAbc()));
            Printer.ABCVisitor pv3 = new Printer.ABCVisitor(d3);
            for (int i = 0; i < d3.methodInfo.size(); i++) { final int fi = i; t(() -> d3.methodInfo.decode(fi, pv3)); }
            for (int i = 0; i < d3.metadataInfo.size(); i++) { final int fi = i; t(() -> d3.metadataInfo.decode(fi, pv3)); }
            for (int i = 0; i < d3.classInfo.size(); i++) { final int fi = i; t(() -> d3.classInfo.decode(fi, pv3)); }
            for (int i = 0; i < d3.scriptInfo.size(); i++) { final int fi = i; t(() -> d3.scriptInfo.decode(fi, pv3)); }
            for (int i = 0; i < d3.methodBodies.size(); i++) { final int fi = i; t(() -> d3.methodBodies.decode(fi, pv3)); }
            Encoder enc3 = new Encoder(d3.majorVersion, d3.minorVersion);
            enc3.addConstantPools(new ConstantPool[] { d3.constantPool });
            enc3.configure(new Decoder[] { d3 });
            for (int i = 0; i < d3.methodInfo.size(); i++) { final int fi = i; t(() -> d3.methodInfo.decode(fi, enc3)); }
            for (int i = 0; i < d3.metadataInfo.size(); i++) { final int fi = i; t(() -> d3.metadataInfo.decode(fi, enc3)); }
            for (int i = 0; i < d3.classInfo.size(); i++) { final int fi = i; t(() -> d3.classInfo.decode(fi, enc3)); }
            for (int i = 0; i < d3.scriptInfo.size(); i++) { final int fi = i; t(() -> d3.scriptInfo.decode(fi, enc3)); }
            for (int i = 0; i < d3.methodBodies.size(); i++) { final int fi = i; t(() -> d3.methodBodies.decode(fi, 2, enc3)); }
            streamAll(d3, pv3, false, null);
        });

        System.out.println("AbcResProbe done methods=" + d.methodInfo.size());
    }
}
