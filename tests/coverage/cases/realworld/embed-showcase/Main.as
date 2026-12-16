package
{
    import flash.display.Sprite;

    public class Main extends Sprite
    {
        [Embed(source="assets/pixel.png")]
        public var Img:Class;

        [Embed(source="assets/tone.mp3")]
        public var Snd:Class;

        [Embed(source="assets/font.ttf", fontName="MyFont", embedAsCFF="false")]
        public var Font:Class;

        [Embed(source="assets/data.xml")]
        public var XmlData:Class;

        [Embed(source="assets/notes.txt", mimeType="application/octet-stream")]
        public var Text:Class;

        [Embed(source="assets/blob.bin", mimeType="application/octet-stream")]
        public var Bin:Class;

        public function Main() {}
    }
}
