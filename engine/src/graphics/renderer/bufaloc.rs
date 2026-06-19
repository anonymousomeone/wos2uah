use std::sync::Arc;

use vulkano::buffer::{Buffer, BufferContents, BufferCreateInfo, BufferUsage, Subbuffer};
use vulkano::command_buffer::{AutoCommandBufferBuilder, BufferCopy, CopyBufferInfo, PrimaryAutoCommandBuffer};
use vulkano::memory::allocator::{AllocationCreateInfo, MemoryAllocatePreference, MemoryTypeFilter, StandardMemoryAllocator};

pub struct BufferAllocation {
    pub offset: u64,
    pub size: u64,
}

/// gpu buffer allocator doohickey (not really)
pub struct SubbufferBufferAllocator<T> {
    pub allocator: Arc<StandardMemoryAllocator>,
    pub buffer: Subbuffer<[T]>,
    pub cursor: u64,
    pub usage: BufferUsage,
}

impl<T> SubbufferBufferAllocator<T> where T: BufferContents + Copy {
    pub fn new(
        allocator: Arc<StandardMemoryAllocator>,
        usage: BufferUsage,
        len: u64
    ) -> SubbufferBufferAllocator<T> {
        let buffer: Subbuffer<[T]> = Buffer::new_slice(
            allocator.clone(), 
            BufferCreateInfo {
                usage: usage | BufferUsage::TRANSFER_DST,
                ..Default::default()
            }, 
            AllocationCreateInfo {
                memory_type_filter: MemoryTypeFilter::PREFER_DEVICE,
                allocate_preference: MemoryAllocatePreference::AlwaysAllocate,
                ..Default::default()
            },
            len
        ).unwrap();

        return SubbufferBufferAllocator { 
            allocator,
            buffer,
            cursor: 0,
            usage,
        };
    }

    pub fn allocate(&mut self, data: Vec<T>, command_buffer: &mut AutoCommandBufferBuilder<PrimaryAutoCommandBuffer>) -> BufferAllocation {
        let byte_size = std::mem::size_of::<T>() as u64;
        let len = data.len() as u64;
        let start = self.cursor;

        let staging_buffer = Buffer::from_iter(
            self.allocator.clone(),
            BufferCreateInfo {
                usage: self.usage | BufferUsage::TRANSFER_SRC,
                ..Default::default()
            },
            AllocationCreateInfo {
                memory_type_filter: MemoryTypeFilter::PREFER_HOST | MemoryTypeFilter::HOST_SEQUENTIAL_WRITE,
                ..Default::default()
            },
            data
        ).unwrap();

        let region = BufferCopy {
            src_offset: 0,
            dst_offset: start * byte_size,
            size: len * byte_size,
            ..Default::default()
        };

        let mut copy_info = CopyBufferInfo::buffers(staging_buffer, self.buffer.clone());
        copy_info.regions = vec![region].into();

        command_buffer.copy_buffer(copy_info).unwrap();

        self.cursor += len;

        return BufferAllocation {
            offset: start,
            size: len,
        };
    }

    /// Look at this shit. Look at this stupid bullshit. 
    /// "Deallocating in 12 minutes and 58 seconds.” 
    /// This shit comes up on my buffer every single day! 
    /// Automatically! “Your buffer needs to deallocate to free up RAM.” 
    /// Every single day! And every single day I click “later.” 
    /// You know why I click “later?” 
    /// Because there’s no option to click “never.” 
    /// I’d like to click “never”, I never want to fulfill these 
    /// bullshit, meaningless, superfluous- I HATE THEM! 
    /// I HATE THESE STUPID DEALLOCATIONS! Look at this shit! Every day this comes up! 
    /// And you know what happens after you click “later” a few times, 
    /// when a few days goes by and you keep clicking “later” and “later” 
    /// cuz you don’t wanna fucking do it, you just want to put it off, 
    /// this automatic bullshit that interrupts your work, 
    /// and makes you turn off your fucking buffer, and you click “later” every day? 
    /// Eventually, it takes away the option to even click “later” and it just says “These are your only options.” 
    /// It’s basically putting a knife to your head and saying you can either- you can either fucking- 
    /// you- you can either wait 11 minutes and we’ll straight deallocate for you, 
    /// or you can just, y’know, bite the bullet and deallocate it now! 
    /// It doesn’t even give you a choice to say no! 
    /// It just comes up, whenever it wants, automatically and says 
    /// “Fuck you, we’re freeing your buffer, no matter what you’re doing in 10 minutes and 47 seconds!” 
    /// Look at this shit! I AM FUCKING RENDERING SOMETHING YOU COCK SUCKER! 
    /// I’M DOING IMPORTANT SHIT! WHY DO YOU NEED TO DEALLOCATE MEMORY? WHAT MEMORY? 
    /// SOME MORE FUCKING BLOATWARE SO THE NSA CAN KEEP WATCHING WHAT I’M DOING, 
    /// LOOKING AT MY DICK PICS AND WATCHING ME JACK OFF? 
    /// SPYING ON ME? OBAMA! YOU FUCKING NI----! I’M A RACIST! YOU MADE ME A RACIST!! 
    pub fn deallocate(&mut self, _allocation: BufferAllocation) {
        panic!(r#"Look at this shit. Look at this stupid bullshit. "Deallocating in 12 minutes and 58 seconds.” This shit comes up on my buffer every single day! Automatically! “Your buffer needs to deallocate to free up RAM.” Every single day! And every single day I click “later.” You know why I click “later?” Because there’s no option to click “never.” I’d like to click “never”, I never want to fulfill these bullshit, meaningless, superfluous- I HATE THEM! I HATE THESE STUPID DEALLOCATIONS! Look at this shit! Every day this comes up! And you know what happens after you click “later” a few times, when a few days goes by and you keep clicking “later” and “later” cuz you don’t wanna fucking do it, you just want to put it off, this automatic bullshit that interrupts your work, and makes you turn off your fucking buffer, and you click “later” every day? Eventually, it takes away the option to even click “later” and it just says “These are your only options.” It’s basically putting a knife to your head and saying you can either- you can either fucking- you- you can either wait 11 minutes and we’ll straight deallocate for you, or you can just, y’know, bite the bullet and deallocate it now! It doesn’t even give you a choice to say no! It just comes up, whenever it wants, automatically and says “Fuck you, we’re freeing your buffer, no matter what you’re doing in 10 minutes and 47 seconds!” Look at this shit! I AM FUCKING RENDERING SOMETHING YOU COCK SUCKER! I’M DOING IMPORTANT SHIT! WHY DO YOU NEED TO DEALLOCATE MEMORY? WHAT MEMORY? SOME MORE FUCKING BLOATWARE SO THE NSA CAN KEEP WATCHING WHAT I’M DOING, LOOKING AT MY DICK PICS AND WATCHING ME JACK OFF? SPYING ON ME? OBAMA! YOU FUCKING NI----! I’M A RACIST! YOU MADE ME A RACIST!!"#);
    }
}