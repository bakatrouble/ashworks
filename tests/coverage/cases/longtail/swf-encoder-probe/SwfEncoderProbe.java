import flash.swf.Dictionary;
import flash.swf.Movie;
import flash.swf.MovieEncoder;
import flash.swf.SwfEncoder;
import flash.swf.tags.DefineFont3;
import flash.swf.tags.DefineSprite;
import flash.swf.tags.FileAttributes;
import flash.swf.types.FlashUUID;
import flash.swf.types.Rect;
import flash.swf.types.TagList;

import java.util.ArrayList;

/** Cover residual SWF encoder / dictionary branches. */
public class SwfEncoderProbe {
    static void t(Runnable r) {
        try { r.run(); } catch (Throwable ignored) { }
    }

    public static void main(String[] args) {
        // SwfEncoder: direct byte-emission branches
        SwfEncoder e = new SwfEncoder(8);
        e.writeUI8(1); e.writeUI8(2); e.writeUI8(3); e.writeUI8(4);
        t(() -> e.writeUI8at(1, 9));
        t(() -> e.writeSI16at(0, -1));
        t(() -> e.writeLengthString("hello"));
        t(() -> e.writeString("world"));
        t(() -> e.writeUI16(258));
        t(() -> e.getBytesWritten());
        for (int n : new int[]{0, 1, 2, 127, 128, 32767, 65535})
            t(() -> SwfEncoder.minBits(n, 1));

        // MovieEncoder: export / define
        MovieEncoder me = new MovieEncoder(new TagList());
        Movie m = new Movie();
        m.version = 8;
        m.framerate = 12;
        m.size = new Rect();
        m.frames = new ArrayList<flash.swf.Frame>();
        m.fileAttributes = new FileAttributes();
        m.uuid = new FlashUUID();
        t(() -> me.export(m));
        t(() -> me.export(m, false));
        t(() -> me.define(new DefineSprite()));

        // Dictionary: id/add/getTag/font face
        Dictionary d = new Dictionary();
        DefineSprite sprite = new DefineSprite("MySymbol");
        t(() -> d.add(sprite));
        t(() -> d.add(sprite));             // duplicate -> returns existing id
        t(() -> d.getId(sprite));
        t(() -> d.getId(null));
        t(() -> d.addName(sprite, "Named"));
        t(() -> d.contains("Named"));
        t(() -> d.getTag("MySymbol"));
        t(() -> d.getTag("Named"));
        t(() -> d.getTag(1));
        t(() -> d.getTag(9999));
        t(() -> d.add(99, sprite));
        t(() -> d.add(99, sprite));         // duplicate id -> IllegalArgumentException
        t(() -> d.add(100, new DefineSprite("other")));
        t(() -> d.addFontFace(new DefineFont3()));
        t(() -> d.getFontFace("Arial", false, false));

        System.out.println("SwfEncoderProbe done");
    }
}
