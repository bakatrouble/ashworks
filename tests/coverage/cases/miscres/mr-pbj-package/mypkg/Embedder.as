package mypkg {
public class Embedder {
    [Embed(source="../shader.pbj", mimeType="application/x-pbj")] public var ShaderAsset:Class;
    public function Embedder() {}
}
}
