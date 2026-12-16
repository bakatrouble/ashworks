package flex.messaging.config;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;

/** Stub for the absent BlazeDS ServicesDependencies class: normal 3-arg ctor
 *  plus the reflective methods ServicesDependenciesWrapper invokes. */
public class ServicesDependencies {
    public ServicesDependencies(String path, String parserClass, String contextRoot) {
    }

    public Set getLazyAssociations(String destination) {
        return new HashSet();
    }

    public String getServerConfigXmlInit() {
        return "init";
    }

    public String getImports() {
        return "imports";
    }

    public String getReferences() {
        return "references";
    }

    public List getChannelClasses() {
        return new ArrayList();
    }

    public void addChannelClass() {
    }

    public void addConfigPath(String path, long modified) {
    }

    public Map getConfigPaths() {
        return new HashMap();
    }
}
