package {
public class Inheritance extends Middle {
    private var y:int = 4;
    public function Inheritance(v:int = 0) { super(); y = v; }
    public function chain():String {
        super.b();
        return b() + a() + y;
    }
}
}
