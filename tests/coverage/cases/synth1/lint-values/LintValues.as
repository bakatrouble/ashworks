package {
    import flash.text.TextField;
public class LintValues {
    public function getObj():LintValues { return this; }
    public function method():int { return 42; }
    public function negUint(u:uint):uint { u = -1; return u; }
    public function badNull(i:int):int { i = null; return i; }
    public function badBool(b:Boolean):Boolean { b = 5; return b; }
    public function retNeg():uint { return -1; }
    public function retBool():Boolean { return 5; }
    public function retNull():int { return null; }
    public function retFunc():Object { return getObj().method; }
    public function comps(s:String, d:Number):Boolean {
        var r:Boolean = false;
        if (s == undefined) r = true;
        if (undefined == s) r = true;
        if (d == NaN) r = true;
        if (NaN == d) r = true;
        return r;
    }
    public function instOf(x:Object):Boolean { return x instanceof String; }
    public function funcArith():Object {
        var v:* = getObj().method * 2;
        var w:* = 2 * getObj().method;
        return v;
    }
    public function scopeChange():Function { var f:Function = getObj().method; return f; }
    public function idxLit(arr:Array):int { return arr[0]; }
    public function levelRead(dyn:Object):void { trace(dyn._level0); }
    public function tfText(tf:TextField):void { tf.text += "x"; }
}
}
