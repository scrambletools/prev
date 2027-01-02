package run.prev;

import android.app.Activity;
import android.app.ActivityManager;
import android.content.ClipData;
import android.content.ClipDescription;
import android.content.Context;
import android.content.Intent;
import android.database.Cursor;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Point;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Process;
import android.provider.OpenableColumns;
import android.view.DragEvent;
import android.view.View;
import java.util.ArrayList;
import tools.scramble.ui.ScrambleActivity;

/** A window of prev's. On a computer that runs Android there can be several, each a process of its own. */
public class Window extends ScrambleActivity implements View.OnDragListener {
    static boolean isComputer(Context context) {
        return context.getPackageManager().hasSystemFeature("android.hardware.type.pc");
    }

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        if (isComputer(this)) {
            getWindow().getDecorView().setOnDragListener(this);
        }
    }

    @Override
    public void onDestroy() {
        boolean closes = isFinishing();
        super.onDestroy();
        if (closes) {
            closed();
        }
    }

    private static Intent window(Context context, int number) {
        String name = number == 0 ? "run.prev.Window" : "run.prev.Window$More" + number;
        return new Intent().setClassName(context, name).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
    }

    static void open(Activity from, int number, String[] addresses) {
        Intent intent = window(from, number).setAction(Intent.ACTION_MAIN);
        if (addresses.length > 0) {
            ArrayList<Uri> files = new ArrayList<>();
            ClipData clip = null;
            for (String address : addresses) {
                Uri file = Uri.parse(address);
                files.add(file);
                if (clip == null) {
                    clip = ClipData.newRawUri("", file);
                } else {
                    clip.addItem(new ClipData.Item(file));
                }
            }
            intent.setAction(Intent.ACTION_SEND_MULTIPLE).setClipData(clip);
            intent.putParcelableArrayListExtra(Intent.EXTRA_STREAM, files);
        }
        int read = Intent.FLAG_GRANT_READ_URI_PERMISSION;
        // prev may not have the right to write a file, and then can't pass it on.
        for (int rights : new int[] {read | Intent.FLAG_GRANT_WRITE_URI_PERMISSION, read, 0}) {
            try {
                from.startActivity(new Intent(intent).addFlags(rights));
                return;
            } catch (SecurityException refused) {
                android.util.Log.w("prev", refused);
            }
        }
    }

    static void again(Context context, int number) {
        context.startActivity(window(context, number).setAction(Intent.ACTION_MAIN));
    }

    static void name(Activity activity, String name) {
        activity.setTitle(name);
        activity.setTaskDescription(new ActivityManager.TaskDescription(name));
    }

    static void fillScreen(Activity activity, boolean fills) {
        if (Build.VERSION.SDK_INT >= 34) {
            int way = fills ? Activity.FULLSCREEN_MODE_REQUEST_ENTER : Activity.FULLSCREEN_MODE_REQUEST_EXIT;
            activity.requestFullscreenMode(way, null);
        }
    }

    static void end(Context context) {
        if (context instanceof Activity) {
            ((Activity) context).finishAndRemoveTask();
        }
        Process.killProcess(Process.myPid());
    }

    /** The name of a file dragged here, and its type. */
    static String[] about(Context context, String address) {
        Uri file = Uri.parse(address);
        String name = null;
        String[] columns = {OpenableColumns.DISPLAY_NAME};
        try (Cursor rows = context.getContentResolver().query(file, columns, null, null, null)) {
            if (rows != null && rows.moveToFirst()) {
                name = rows.getString(0);
            }
        } catch (RuntimeException refused) {
            android.util.Log.w("prev", refused);
        }
        return new String[] {name, context.getContentResolver().getType(file)};
    }

    /** Starts a drag of a file, of text or of both, with a picture of it under the pointer. */
    static void drag(Activity activity, String[] types, String path, String type, String text, int[] picture, int width, int height)
            throws java.io.IOException {
        View view = activity.getWindow().getDecorView();
        Uri file = path == null ? null : SharedFile.address(activity, path, type);
        ClipData.Item item = new ClipData.Item(text, null, file);
        ClipData clip = new ClipData(new ClipDescription("prev", types), item);
        View.DragShadowBuilder shadow = new View.DragShadowBuilder(view) {
            final Bitmap bitmap = width > 0
                    ? Bitmap.createBitmap(picture, width, height, Bitmap.Config.ARGB_8888)
                    : null;

            @Override
            public void onProvideShadowMetrics(Point size, Point touch) {
                size.set(Math.max(width, 1), Math.max(height, 1));
                touch.set(size.x / 2, size.y / 2);
            }

            @Override
            public void onDrawShadow(Canvas canvas) {
                if (bitmap != null) {
                    canvas.drawBitmap(bitmap, 0, 0, null);
                }
            }
        };
        int rights = View.DRAG_FLAG_GLOBAL | View.DRAG_FLAG_GLOBAL_URI_READ;
        if (!view.startDragAndDrop(clip, shadow, activity, rights)) {
            ended(false);
        }
    }

    @Override
    public boolean onDrag(View view, DragEvent event) {
        float scale = getResources().getDisplayMetrics().density;
        float x = event.getX() / scale;
        float y = event.getY() / scale;
        boolean own = event.getLocalState() != null;
        switch (event.getAction()) {
            case DragEvent.ACTION_DRAG_STARTED:
                return offered(types(event.getClipDescription()));
            case DragEvent.ACTION_DRAG_ENTERED:
                break;
            case DragEvent.ACTION_DRAG_LOCATION:
                over(x, y);
                break;
            case DragEvent.ACTION_DRAG_EXITED:
                left();
                break;
            case DragEvent.ACTION_DROP:
                requestDragAndDropPermissions(event);
                ArrayList<String> files = new ArrayList<>();
                CharSequence text = null;
                ClipData clip = event.getClipData();
                for (int index = 0; index < clip.getItemCount(); index++) {
                    ClipData.Item item = clip.getItemAt(index);
                    if (item.getUri() != null) {
                        files.add(item.getUri().toString());
                    }
                    if (text == null) {
                        text = item.getText();
                    }
                }
                String said = text == null ? null : text.toString();
                return dropped(x, y, own, types(clip.getDescription()), files.toArray(new String[0]), said);
            case DragEvent.ACTION_DRAG_ENDED:
                if (own) {
                    ended(event.getResult());
                }
                break;
            default:
                return false;
        }
        return true;
    }

    private static String[] types(ClipDescription about) {
        String[] types = new String[about == null ? 0 : about.getMimeTypeCount()];
        for (int index = 0; index < types.length; index++) {
            types[index] = about.getMimeType(index);
        }
        return types;
    }

    private native void closed();

    private static native boolean offered(String[] types);

    private static native void over(float x, float y);

    private static native void left();

    private static native boolean dropped(float x, float y, boolean own, String[] types, String[] files, String text);

    private static native void ended(boolean taken);

    public static final class More1 extends Window {}

    public static final class More2 extends Window {}

    public static final class More3 extends Window {}

    public static final class More4 extends Window {}

    public static final class More5 extends Window {}

    public static final class More6 extends Window {}

    public static final class More7 extends Window {}
}
