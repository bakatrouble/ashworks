package {
    [Managed]
    public class ManagedClean {
        [Managed(mode="hierarchical")]
        public var hier:Object;

        [Managed(mode="association")]
        public var assoc:Object;

        [Managed(mode="manual")]
        public var manual:Object;

        [Managed]
        public var plain:Object;

        public function get displayName():String {
            return "ManagedClean";
        }

        public function ManagedClean() {
        }
    }
}
