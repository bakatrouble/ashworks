package {
  [RemoteClass(alias="com.example.Meta")]
  [Effect(name="probeEffect", event="probeEvent")]
  [Mixin("com.example.MetaMixin")]
  [AccessibilityClass(implementation="mx.accessibility.ButtonAccImpl")]
  public class Meta {
    public var value:int = 1;
  }
}
