package com.acme {
  public class Foo {
    public var label:String = "foo";
    public function Foo() {}
    public function hello(name:String):String { return "hi " + name + " " + label; }
  }
}
