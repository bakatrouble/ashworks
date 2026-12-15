package {
  import mx.modules.IModule;
  import flash.display.Sprite;
  public class ProbeModule extends Sprite implements IModule {
    public function ProbeModule() {}
    public function ping():String { return "pong"; }
  }
}
