package appmodel
{
    import mx.collections.ArrayCollection;

    [Bindable]
    public class AppModel
    {
        public var title:String = "Dashboard";
        public var entries:ArrayCollection = new ArrayCollection([
            new Item("alpha"), new Item("beta"), new Item("gamma")]);
        public var tags:Array = ["x", "y", "z"];
        public var current:Item = new Item("");

        public function load():void
        {
            title = "Loaded";
            entries.addItem(new Item("delta"));
        }
        public function save():void
        {
            current.name = String(entries.length);
        }
    }
}
