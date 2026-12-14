import flash.swf.MovieMetaData;
public class MetaProbe {
  public static void main(String[] args) throws Exception {
    new MovieMetaData(new java.io.FileInputStream(args[0]), null);
  }
}
