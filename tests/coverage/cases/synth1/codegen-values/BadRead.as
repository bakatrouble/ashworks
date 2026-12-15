package {
public class BadRead {
    public function set writeOnly(v:int):void {}
    public function badRead():void { trace(writeOnly); }
}
}
