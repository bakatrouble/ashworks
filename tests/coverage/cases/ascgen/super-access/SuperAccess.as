package {
public class SuperAccess extends Base {
    public function SuperAccess() { super(); }
    override public function get val():int { return super.val + 1; }
    override public function set val(v:int):void { super.val = v + 2; }
    public function run():String {
        super.prop = 9;
        var a:int = super.prop;
        var b:String = super.ping();
        this.val = 4;
        return b + ":" + a + ":" + val;
    }
}
}
