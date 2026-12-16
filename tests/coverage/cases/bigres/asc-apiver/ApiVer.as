package {
public class ApiVer {
    [API(9)]
    public var v9:int = 9;
    [API(10, 11)]
    public var v10:int = 10;
    [Version("10.1")]
    public var v101:int = 101;
    [Version("air1.5")]
    public var vAir15:int = 15;
    [Version("air2.0")]
    public var vAir20:String = "air2";
    [Version("10.0.32")]
    public var v10032:int = 10032;
    [API(9)]
    [Version("10")]
    public var both:int = 1;
    [API(9)]
    public function apiMethod(x:int):int { return x + v9; }
    [Version("airAthena")]
    public function airMethod():String { return vAir20; }
    public function plain():int { return v10 + v101 + both; }
}
}
