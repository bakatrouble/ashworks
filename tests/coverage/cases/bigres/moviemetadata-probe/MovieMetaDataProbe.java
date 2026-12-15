import java.io.*;
import java.nio.file.*;
import java.util.*;
import flash.swf.MovieMetaData;

/** Direct probe: parse each staged SWF through flash.swf.MovieMetaData
 * (TagDecoder -> collectActions/walkActions over DoAction, DoInitAction,
 * DefineSprite, DefineButton/2 and PlaceObject clip actions), then read
 * back the collected maps through the public getters. */
public class MovieMetaDataProbe
{
    public static void main(String[] args) throws Exception
    {
        for (String arg : args)
        {
            byte[] bytes = Files.readAllBytes(Paths.get(arg));
            try
            {
                MovieMetaData md = new MovieMetaData(bytes, new byte[0]);
                int names = 0;
                for (int off = 0; off < 4000; off += 17)
                {
                    if (md.getFunctionName(off) != null) names++;
                    md.getOpCode(off);
                    md.getDebugModule(off);
                }
                int lines = 0;
                Iterator it = md.getFunctionLines();
                while (it.hasNext()) { it.next(); lines++; }
                System.out.println(arg + " actions=" + md.actions.size()
                        + " modules=" + md.modules.size()
                        + " functions=" + md.functionNames.size()
                        + " named=" + names + " lines=" + lines
                        + " skip=" + md.skipOffsets.size()
                        + " mxml=" + md.mxml.size());
            }
            catch (Throwable ex)
            {
                System.out.println(arg + " ex=" + ex.getClass().getSimpleName() + ": " + ex.getMessage());
            }
        }
    }
}
