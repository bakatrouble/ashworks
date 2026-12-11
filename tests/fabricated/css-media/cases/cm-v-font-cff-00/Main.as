package {
import flash.display.Sprite;
public class Main extends Sprite {
[Embed(source="f.ttf", fontName="CffFace", mimeType="application/x-font", embedAsCFF="true")]
public var F1:Class;
[Embed(source="f.ttf", fontName="CffFace2", mimeType="application/x-font", embedAsCFF="false", advancedAntiAliasing="true")]
public var F2:Class;
public function Main() {}
}
}
