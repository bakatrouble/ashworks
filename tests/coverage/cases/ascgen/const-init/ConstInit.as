package {
public class ConstInit {
    public static const A:int = 3;
    public static const B:int = A * 2 + 1;
    public static const S:String = "a" + "b";
    public const INST:Number = B / 2;
    public const ARR:Array = [1,2,3];
    public const OBJ:Object = {x:1,y:2};
    public function run():void { trace(A, B, S, INST, ARR.length, OBJ.x); }
}
}
