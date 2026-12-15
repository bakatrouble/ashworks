package {
public class ScannerNumbers {
    public var a:* = 1d;
    public var b:* = 2m;
    public var c:* = 3i;
    public var d:* = 4u;
    public var e:* = 0d;
    public var f:* = 0i;
    public var g:* = 0x1Fu;
    public var h:* = 0x10i;
    public var i:* = 1.5d;
    public var j:* = 1.5m;
    public var k:* = 1e2d;
    public var l:* = 1e2m;
    public function bad():void { var x:* = 1e; var y:* = 1e+; }
}
}
