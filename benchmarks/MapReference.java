// Standalone measurement probe. Compile against the local MiEx classes only.
// The command file must load a disposable copy, since MiEx may write session.lock.
import nl.bramstout.mcworldexporter.MCWorldExporter;
import java.awt.image.BufferedImage;
import java.util.Arrays;

public final class MapReference {
    public static void main(String[] args) {
        try {
            long start = System.nanoTime();
            MCWorldExporter.main(new String[]{"-offlineMode","-cli","-skipWorldResourcePackCheck","-commandFile",args[0]});
            var world = MCWorldExporter.getApp().getWorld();
            if (world == null || world.isPaused()) throw new IllegalStateException("World unavailable");
            System.out.println("Startup and world (us) " + (System.nanoTime()-start)/1000);
            BufferedImage frame = new BufferedImage(128,128,BufferedImage.TYPE_INT_ARGB);
            var g = frame.createGraphics();
            int loaded = 0;
            for (int pass=0; pass<2; ++pass) {
                long[] samples = new long[24];
                for(int dx=0;dx<24;++dx){
                    long begin=System.nanoTime();
                    for(int z=0;z<8;++z) for(int x=0;x<8;++x){
                        var c=world.getChunk(145+dx+x,-42+z);
                        if(c==null) throw new IllegalStateException("Missing chunk");
                        if(c.getChunkImageForZoomLevel(4)==null){
                            c.setFullReRender(true);
                            c.setRenderRequested(true);
                            c.renderChunkImage();
                            ++loaded;
                        }
                        var img=c.getChunkImageForZoomLevel(4);
                        if(img==null || img.getWidth()!=16) throw new IllegalStateException("Missing surface");
                        g.drawImage(img,x*16,z*16,null);
                    }
                    samples[dx]=(System.nanoTime()-begin)/1000;
                }
                Arrays.sort(samples);
                System.out.printf("pass %d generated %d total %d us pan p50 %d p95 %d us pixel %08x%n", pass, loaded, Arrays.stream(samples).sum(),samples[11],samples[22],frame.getRGB(60,60));
            }
            g.dispose();
            System.exit(0);
        } catch(Throwable t) {
            t.printStackTrace();
            System.exit(1);
        }
    }
}
