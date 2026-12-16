package {
import flash.display.Sprite;
public class Main extends Sprite {
    [Embed(source="assets/opaque.png", mimeType="image/png")] public var Opaque:Class;
    [Embed(source="assets/alpha.png")] public var Alpha:Class;
    [Embed(source="assets/transparent.gif")] public var Gif:Class;
    [Embed(source="assets/photo.jpg")] public var Jpg:Class;
    public function Main() {}
}
}
