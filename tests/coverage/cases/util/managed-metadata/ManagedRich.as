package {
    [Managed(destination="remote-destination")]
    public class ManagedRich {
        [Managed(mode="hierarchical")]
        public var hierarchicalProp:Object;

        [Managed(mode="association")]
        public var associationProp:Object;

        [Managed(mode="manual")]
        public var manualProp:Object;

        [Managed(mode="not-a-mode")]
        public var invalidProp:Object;

        [Managed]
        public var defaultProp:Object;

        [Managed(mode="hierarchical")]
        public function get conflictProp():Object {
            return hierarchicalProp;
        }

        [Managed(mode="manual")]
        public function set conflictProp(value:Object):void {
            manualProp = value;
        }

        [Managed]
        public function get computed():Object {
            return associationProp;
        }

        [Managed]
        public function set computed(value:Object):void {
            associationProp = value;
        }

        public function ManagedRich() {
        }
    }
}
