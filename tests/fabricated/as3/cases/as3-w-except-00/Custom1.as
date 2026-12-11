package {
public class Custom1 extends Error {
public function Custom1(m:String) { super(m); }
public function kind():String { return "custom:" + message; }
}
}
