package {
    import flash.display.Sprite;

    public class EmbedVars extends Sprite {
        [Embed(source="assets/pixel.png")]
        public var Img:Class;

        [Embed(source="assets/data.xml", mimeType="application/octet-stream")]
        public var Data:Class;

        [Embed(source="assets/pixel.png#symbol")]
        public static var Sym:Class;

        [Embed(source="assets/data.xml")]
        public var Text:String;

        [Embed(source="assets/missing.png")]
        public var Missing:Class;

        [Embed(source="assets/data.xml", width="1", height="1")]
        public var Sized:Class;

        public function EmbedVars() {
            super();
        }
    }
}
