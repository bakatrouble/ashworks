package com.acme {
  public class NsApi {
    public var tag:String = "ns";
    public function NsApi() {}
    public function id(s:String):String { return tag + ":" + s; }
  }
}
