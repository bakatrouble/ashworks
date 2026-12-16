package {
public class ConstMember implements IMemb {
    public function im():void {}
    public function m(cond:Boolean, i:IMemb):void {
        var s:String = (cond ? "1" : 22.22).toString();
        trace(i.im);
        i.im();
        trace(undefinedVarRead);
        nosuchAssignTarget = 5;
        trace(s);
    }
    public function pkg():void {
        trace(flash.utils.nosuchThing);
        var p:* = flash.utils;
        trace(p);
    }
}
}
