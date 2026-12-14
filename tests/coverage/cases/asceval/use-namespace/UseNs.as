package {
public class UseNs {
    NS1 var a:int = 1;
    NS2 var b:int = 2;
    private var c:int = 3;
    public function f():int {
        use namespace NS1;
        use namespace NS2;
        return a + b + c;
    }
    NS1 function g():int { return f(); }
}
}
