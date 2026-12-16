package {
public class ClassInheritance extends Mid {
    private var secret:String = "s";
    internal var pkgVar:int = 1;
    public function ClassInheritance() { super(7); }
    override public function size():int { return super.size() * 2; }
    override public function get label():String { return super.label + "!"; }
    public function run():String { return label + ":" + size() + ":" + COUNT + ":" + secret + pkgVar; }
}
}
