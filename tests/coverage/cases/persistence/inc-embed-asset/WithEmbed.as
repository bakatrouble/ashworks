package {
import flash.display.Sprite;
  public class WithEmbed extends Sprite {
    [Embed(source="assets/dot.png")]
    public var ImgP:Class;
    public function WithEmbed() {}
  }
}
