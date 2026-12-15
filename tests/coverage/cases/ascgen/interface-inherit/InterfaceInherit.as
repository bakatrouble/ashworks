package {
public class InterfaceInherit implements I2 {
    public function one():int { return 1; }
    public function two():int { return 2; }
    public function get v():String { return "v"; }
    public function run():int { return one()+two()+v.length; }
}
}
