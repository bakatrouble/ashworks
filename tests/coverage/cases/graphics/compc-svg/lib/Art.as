package lib {
import flash.display.Sprite;
public class Art extends Sprite {
    [Embed(source="../lib/art.svg")]
    public var ArtClass:Class;
    public function Art() {}
}
}
