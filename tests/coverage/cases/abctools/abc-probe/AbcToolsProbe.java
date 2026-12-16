package macromedia.abc;

import java.io.File;
import java.nio.file.Files;

public class AbcToolsProbe {
    public static void main(String[] args) throws Throwable {
        for (String path : args) {
            byte[] bytes = Files.readAllBytes(new File(path).toPath());
            Decoder d = new Decoder(new BytecodeBuffer(bytes));

            // ConstantPool getters across every index of every table.
            ConstantPool cp = d.constantPool;
            for (int i = 0; i < cp.intpositions.length; i++) cp.getInt(i);
            for (int i = 0; i < cp.uintpositions.length; i++) cp.getLong(i);
            for (int i = 0; i < cp.doublepositions.length; i++) cp.getDouble(i);
            for (int i = 0; i < cp.decimalpositions.length; i++) cp.getDecimal(i);
            for (int i = 0; i < cp.strpositions.length; i++) {
                try { cp.getString(i); } catch (DecoderException e) {}
            }
            for (int i = 0; i < cp.nspositions.length; i++) {
                try { cp.getNamespaceName(i); cp.getNamespaceKind(i); } catch (DecoderException e) {}
            }
            for (int i = 0; i < cp.nsspositions.length; i++) {
                try { cp.getNamespaceSet(i); } catch (DecoderException e) {}
            }
            for (int i = 0; i < cp.mnpositions.length; i++) {
                try { cp.getQName(i); cp.getMultiName(i); cp.getGeneralMultiname(i); } catch (DecoderException e) {}
            }
            try {
                for (int i = 0; i < cp.strpositions.length; i++) cp.get(i, 0x01);
                for (int i = 0; i < cp.decimalpositions.length; i++) cp.get(i, 0x02);
                for (int i = 0; i < cp.intpositions.length; i++) cp.get(i, 0x03);
                for (int i = 0; i < cp.uintpositions.length; i++) cp.get(i, 0x04);
                for (int i = 0; i < cp.doublepositions.length; i++) cp.get(i, 0x06);
                for (int i = 0; i < cp.mnpositions.length; i++) { cp.get(i, 0x07); cp.get(i, 0x0D); }
                for (int i = 0; i < cp.nspositions.length; i++) cp.get(i, 0x08);
                for (int i = 0; i < cp.mnpositions.length; i++) { cp.get(i, 0x09); cp.get(i, 0x0E); cp.get(i, 0x1B); cp.get(i, 0x1C); cp.get(i, 0x1D); }
                for (int i = 0; i < cp.nsspositions.length; i++) cp.get(i, 0x15);
                cp.get(0, 0x01);
            } catch (DecoderException e) {}

            // Decode every table with a high-level visitor.
            Printer.ABCVisitor pv = new Printer.ABCVisitor(d);
            for (int i = 0; i < d.methodInfo.size(); i++) d.methodInfo.decode(i, pv);
            for (int i = 0; i < d.metadataInfo.size(); i++) d.metadataInfo.decode(i, pv);
            for (int i = 0; i < d.classInfo.size(); i++) d.classInfo.decode(i, pv);
            for (int i = 0; i < d.scriptInfo.size(); i++) d.scriptInfo.decode(i, pv);

            // Decode every method body with both an opcode visitor and the printer's
            // opcode visitor, exercising the OP_* dispatch and print methods.
            OpcodeVisitor ov = new OpcodeVisitor();
            for (int i = 0; i < d.methodBodies.size(); i++) {
                d.methodBodies.decode(i, ov);
                d.methodBodies.decode(i, pv);
            }
            System.out.println(path + " minor=" + d.minorVersion + " major=" + d.majorVersion
                + " methods=" + d.methodInfo.size() + " bodies=" + d.methodBodies.size()
                + " cpool=" + cp.size());
        }
    }
}
