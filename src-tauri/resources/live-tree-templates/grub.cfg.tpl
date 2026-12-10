if loadfont /boot/grub/unicode.pf2 ; then
    set gfxpayload=keep
    insmod gfxterm_background
    insmod jpeg
    insmod png
    set gfxmode=1920x1080,1280x1024,1024x768,auto
    set gfxpayload=keep
    insmod efi_gop
    insmod efi_uga
    insmod video_bochs
    insmod video_cirrus
    insmod gfxterm
    terminal_output gfxterm
else
    set gfxmode=1920x1080,1280x1024,1024x768,auto
    insmod all_video
fi

loadfont /boot/grub/themes/soploslinux/dejavu_mono_14.pf2
loadfont /boot/grub/themes/soploslinux/noto_sans_14.pf2
loadfont /boot/grub/themes/soploslinux/noto_sans_18.pf2
loadfont /boot/grub/themes/soploslinux/noto_sans_bold_18.pf2
set theme=/boot/grub/themes/soploslinux/theme.txt

#set menu_color_normal=white/black
#set menu_color_highlight=black/light-gray

set default=0
set timeout=15

menuentry "{menuName} - Live" --class os {
    linux /boot/vmlinuz root=live:LABEL={volumeId} rd.live.image quiet splash loglevel=1 rd.live.dir=/live rd.live.squashimg=filesystem.squashfs
    initrd /boot/initrd.img
    boot
}
menuentry "{menuName} - Basic Mode" --class recovery {
    linux /boot/vmlinuz root=live:LABEL={volumeId} rd.live.image loglevel=7 rd.live.dir=/live rd.live.squashimg=filesystem.squashfs
    initrd /boot/initrd.img
    boot
}
submenu "Memory test (Memtest86+)" --class memtest {
    if [ "$grub_platform" = "efi" ]; then
        menuentry "Memtest86+" --class memtest {
            insmod part_gpt
            insmod fat
            insmod efi_gop
            insmod efi_uga
            chainloader /boot/memtest86+x64.efi
        }
    else
        menuentry "Memtest86+" {
            linux16 /boot/memtest86+x64.bin
        }
    fi
}
menuentry "Boot from first hard drive" --class uefi {
    insmod part_msdos
    insmod part_gpt
    insmod chain
    set root=(hd0)
    chainloader +1
}