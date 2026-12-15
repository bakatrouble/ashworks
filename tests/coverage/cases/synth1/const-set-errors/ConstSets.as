package {
public class ConstSets {
    public const memberConst:int = 5;
    private var privateMember:int = 1;
    public function get readOnly():int { return 1; }
    public function m(other:ConstSets, flag:Boolean):void {
        memberConst = 6;
        readOnly = 7;
        nosuchVar = 8;
        other.privateMember = 9;
        other.nosuchProp = 10;
        ConstSets = 11;
        this.m = 12;
        const localConst:int = 1;
        localConst = 2;
        var cf:Function = function():void { localConst = 3; };
        (1 + 2) = 3;
        if (flag) branched = "x";
        var branched:String = "y";
        var vec:Vector.<int> = new Vector.<int>(2);
        vec[0] = "str";
        trace(cf, branched, vec[0]);
    }
}
}
