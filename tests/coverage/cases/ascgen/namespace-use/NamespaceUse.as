package {
public class NamespaceUse {
    A var x:int = 1;
    B var x:int = 2;
    public var plain:int = 3;
    public function run():void {
        use namespace A;
        x = 10;
        A::x = 20;
        B::x = 30;
        use namespace B;
        x = 40;
        var a:int = A::x;
        var b:int = B::x;
        trace(x, a, b, plain);
    }
}
}
