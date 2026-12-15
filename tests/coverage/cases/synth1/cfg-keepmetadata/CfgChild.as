package {
public class CfgChild {
    [Embed(source="note.txt", mimeType="application/octet-stream")]
    public static var note:String;
    public function m():void { trace(note); }
    public function cfg():String { return CFG::X; }
}
}
