package {
  public class Main implements IThird {
    public function Main() {}
    public function first():void {}
    public function second():void {}
    public function third():void {}
  }
}
interface IFirst { function first():void; }
interface ISecond extends IFirst { function second():void; }
interface IThird extends ISecond { function third():void; }
