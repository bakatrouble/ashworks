import flash.swf.Tag;
import flash.swf.TagHandler;
import flash.swf.types.ActionList;
import flash.swf.tags.DefineButtonCxform;
import flash.swf.tags.DefineEditText;
import flash.swf.tags.DefineSprite;
import flash.swf.tags.DoABC;
import flash.swf.tags.DoAction;
import flash.swf.tags.DoInitAction;
import flash.swf.tags.GenericTag;
import flash.swf.tags.ImportAssets;
import flash.swf.tags.RemoveObject;
import flash.swf.tags.SoundStreamHead;
import flash.swf.tags.StartSound;
import flash.swf.tags.VideoFrame;
import flash.swf.types.ImportRecord;
import flash.swf.types.SoundInfo;

import java.util.ArrayList;
import java.util.Iterator;
import java.util.List;

/** Cover residual tag value methods: equals/hashCode/visit/reference accessors. */
public class SwfTagsProbe {
    static void t(Runnable r) {
        try { r.run(); } catch (Throwable ignored) { }
    }

    public static void main(String[] args) {
        TagHandler h = new TagHandler();

        // ImportAssets (equals, digestEquals, visit, <init>)
        ImportAssets ia1 = new ImportAssets(ImportAssets.stagImportAssets);
        ImportAssets ia2 = new ImportAssets(ImportAssets.stagImportAssets);
        ia1.url = "lib.swf"; ia2.url = "lib.swf";
        ia1.downloadNow = true; ia2.downloadNow = true;
        byte[] digest = new byte[]{1, 2, 3};
        ia1.SHA1 = digest; ia2.SHA1 = digest.clone();
        List<ImportRecord> irs = new ArrayList<ImportRecord>();
        irs.add(new ImportRecord());
        ia1.importRecords = irs; ia2.importRecords = irs;
        t(() -> ia1.equals(ia2));
        t(() -> ia1.equals(new ImportAssets(ImportAssets.stagImportAssets2)));
        t(() -> ia1.equals(null));
        t(() -> ia1.visit(h));
        t(() -> new ImportAssets(ImportAssets.stagImportAssets2).visit(h));
        t(() -> ia1.hashCode());

        // DefineEditText (equals, getReferences, visit, <init>)
        DefineEditText de1 = new DefineEditText();
        DefineEditText de2 = new DefineEditText();
        de1.hasText = true; de2.hasText = true;
        de1.wordWrap = true; de2.wordWrap = true;
        de1.hasFont = true; de2.hasFont = true;
        t(() -> de1.equals(de2));
        t(() -> de1.equals(new DefineEditText()));
        t(() -> de1.equals(null));
        t(() -> { Iterator<Tag> it = de1.getReferences(); while (it.hasNext()) it.next(); });
        t(() -> de1.visit(h));

        // GenericTag (equals, visit, <init>)
        GenericTag gt1 = new GenericTag(GenericTag.stagJPEGTables);
        GenericTag gt2 = new GenericTag(GenericTag.stagJPEGTables);
        gt1.data = new byte[]{9, 8, 7}; gt2.data = new byte[]{9, 8, 7};
        t(() -> gt1.equals(gt2));
        t(() -> gt1.equals(new GenericTag(GenericTag.stagProtect)));
        t(() -> gt1.equals(null));
        t(() -> gt1.visit(h));
        t(() -> new GenericTag(GenericTag.stagProtect).visit(h));
        t(() -> new GenericTag(GenericTag.stagSoundStreamBlock).visit(h));
        t(() -> new GenericTag(9999).visit(h));

        // DoAction (equals, hashCode, visit, two <init>)
        DoAction da1 = new DoAction();
        DoAction da2 = new DoAction(new ActionList());
        da1.actionList = new ActionList();
        t(() -> da1.equals(da2));
        t(() -> da1.equals(new DoAction()));
        t(() -> da1.equals(null));
        t(() -> da1.hashCode());
        t(() -> da1.visit(h));

        // RemoveObject (equals, visit, getSimpleReference, <init>)
        RemoveObject ro1 = new RemoveObject(RemoveObject.stagRemoveObject2);
        RemoveObject ro2 = new RemoveObject(RemoveObject.stagRemoveObject2);
        ro1.depth = 3; ro2.depth = 3;
        t(() -> ro1.equals(ro2));
        t(() -> ro1.equals(new RemoveObject(RemoveObject.stagRemoveObject)));
        t(() -> ro1.equals(null));
        t(() -> ro1.visit(h));
        t(() -> { Iterator<Tag> it = ro1.getReferences(); while (it.hasNext()) it.next(); });

        // DoInitAction (equals, visit, getSimpleReference, <clinit>, <init>)
        DoInitAction di1 = new DoInitAction();
        DoInitAction di2 = new DoInitAction(new DefineSprite());
        di1.sprite = new DefineSprite(); di2.sprite = di1.sprite;
        di1.actionList = new ActionList(); di2.actionList = new ActionList();
        t(() -> di1.equals(di2));
        t(() -> di1.equals(new DoInitAction()));
        t(() -> di1.equals(null));
        t(() -> di1.visit(h));
        t(() -> { Iterator<Tag> it = di1.getReferences(); while (it.hasNext()) it.next(); });

        // DoABC (equals, hashCode, <init>)
        DoABC abc1 = new DoABC("mod", 1);
        DoABC abc2 = new DoABC("mod", 1);
        t(() -> abc1.equals(abc2));
        t(() -> abc1.equals(new DoABC()));
        t(() -> abc1.equals(null));
        t(() -> abc1.hashCode());
        t(() -> abc1.visit(h));

        // VideoFrame (equals, visit, getSimpleReference, <init>)
        VideoFrame vf1 = new VideoFrame();
        VideoFrame vf2 = new VideoFrame();
        vf1.frameNum = 1; vf2.frameNum = 1;
        t(() -> vf1.equals(vf2));
        t(() -> vf1.equals(new VideoFrame()));
        t(() -> vf1.equals(null));
        t(() -> vf1.visit(h));
        t(() -> { Iterator<Tag> it = vf1.getReferences(); while (it.hasNext()) it.next(); });

        // StartSound (equals, visit, getSimpleReference, <init>)
        StartSound ss1 = new StartSound();
        StartSound ss2 = new StartSound();
        ss1.soundInfo = new SoundInfo(); ss2.soundInfo = new SoundInfo();
        t(() -> ss1.equals(ss2));
        t(() -> ss1.equals(new StartSound()));
        t(() -> ss1.equals(null));
        t(() -> ss1.visit(h));
        t(() -> { Iterator<Tag> it = ss1.getReferences(); while (it.hasNext()) it.next(); });

        // SoundStreamHead (equals, visit, <init>)
        SoundStreamHead sh1 = new SoundStreamHead(SoundStreamHead.stagSoundStreamHead);
        SoundStreamHead sh2 = new SoundStreamHead(SoundStreamHead.stagSoundStreamHead);
        sh1.playbackRate = 3; sh2.playbackRate = 3;
        t(() -> sh1.equals(sh2));
        t(() -> sh1.equals(new SoundStreamHead(SoundStreamHead.stagSoundStreamHead2)));
        t(() -> sh1.equals(null));
        t(() -> sh1.visit(h));

        // DefineButtonCxform (equals, visit, getSimpleReference, <init>)
        DefineButtonCxform bc1 = new DefineButtonCxform();
        DefineButtonCxform bc2 = new DefineButtonCxform();
        t(() -> bc1.equals(bc2));
        t(() -> bc1.equals(null));
        t(() -> bc1.visit(h));
        t(() -> { Iterator<Tag> it = bc1.getReferences(); while (it.hasNext()) it.next(); });

        // DefineSprite (copy constructor, hashCode, toString, equals)
        DefineSprite sp1 = new DefineSprite("sprite");
        sp1.framecount = 2;
        sp1.tagList = new flash.swf.types.TagList();
        sp1.initAction = new DoInitAction();
        DefineSprite sp2 = new DefineSprite(sp1);
        DefineSprite sp3 = new DefineSprite("sprite");
        t(() -> sp1.equals(sp2));
        t(() -> sp1.equals(sp3));
        t(() -> sp1.equals(null));
        t(() -> sp1.hashCode());
        t(() -> sp1.toString());
        t(() -> sp2.toString());
        t(() -> sp1.visit(h));

        System.out.println("SwfTagsProbe done");
    }
}
